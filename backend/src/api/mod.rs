//! Lapisan HTTP API v1: server `std::net`, routing, CORS, dan dispatch handler.

pub mod error;
pub mod handlers;
pub mod http;
mod util;
mod validate;

use std::io::BufReader;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

use postgres::Client;

use crate::api::error::ApiError;
use crate::api::handlers::{auth, catalog, dashboard, inventory, orders, products, qc};
use crate::api::http::{Request, Response};

const DEFAULT_ALLOWED_ORIGINS: [&str; 2] = ["http://localhost:5173", "http://127.0.0.1:5173"];

/// State bersama per server (URL database + daftar origin CORS yang diizinkan).
#[derive(Clone)]
pub struct AppState {
    database_url: Arc<str>,
    allowed_origins: Arc<Vec<String>>,
}

impl AppState {
    pub fn new(database_url: impl Into<String>) -> Self {
        Self {
            database_url: Arc::from(database_url.into()),
            allowed_origins: Arc::new(
                DEFAULT_ALLOWED_ORIGINS
                    .iter()
                    .map(|origin| (*origin).to_owned())
                    .collect(),
            ),
        }
    }

    pub fn with_allowed_origins(mut self, origins: Vec<String>) -> Self {
        self.allowed_origins = Arc::new(origins);
        self
    }

    pub fn connect(&self) -> Result<Client, ApiError> {
        crate::db::connect(&self.database_url)
            .map_err(|err| ApiError::internal(format!("koneksi database gagal: {err}")))
    }

    fn is_allowed_origin(&self, origin: &str) -> bool {
        self.allowed_origins.iter().any(|allowed| allowed == origin)
    }
}

/// Server HTTP sinkron: satu thread per koneksi.
pub struct Server {
    listener: TcpListener,
    state: AppState,
}

impl Server {
    pub fn bind(addr: SocketAddr, database_url: impl Into<String>) -> std::io::Result<Self> {
        let listener = TcpListener::bind(addr)?;
        Ok(Self {
            listener,
            state: AppState::new(database_url),
        })
    }

    pub fn with_state(listener: TcpListener, state: AppState) -> Self {
        Self { listener, state }
    }

    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Jalankan loop accept tanpa henti.
    pub fn serve(self) -> std::io::Result<()> {
        let addr = self.listener.local_addr()?;
        println!(
            "{} HTTP server mendengarkan di http://{}",
            env!("CARGO_PKG_NAME"),
            addr
        );
        for incoming in self.listener.incoming() {
            match incoming {
                Ok(stream) => {
                    let state = self.state.clone();
                    thread::spawn(move || {
                        if let Err(err) = handle_connection(stream, &state) {
                            eprintln!("[http] koneksi gagal: {err}");
                        }
                    });
                }
                Err(err) => eprintln!("[http] accept gagal: {err}"),
            }
        }
        Ok(())
    }

    /// Jalankan server di thread latar (untuk test).
    pub fn spawn(self) -> thread::JoinHandle<()> {
        thread::spawn(move || {
            if let Err(err) = self.serve() {
                eprintln!("[http] server berhenti: {err}");
            }
        })
    }
}

fn handle_connection(mut stream: TcpStream, state: &AppState) -> std::io::Result<()> {
    http::configure_stream(&stream)?;
    let read_stream = stream.try_clone()?;
    let mut reader = BufReader::new(read_stream);

    let head = match http::read_head(&mut reader) {
        Ok(Some(head)) => head,
        Ok(None) => return Ok(()),
        Err(err) => {
            let response = err.to_response();
            return http::write_response(&mut stream, &response, None);
        }
    };

    let origin = head.headers.get("origin").cloned();
    let allowed_origin = origin
        .as_deref()
        .filter(|value| state.is_allowed_origin(value));

    if head.method == "OPTIONS" {
        let mut response = Response::empty(204)
            .with_header("Access-Control-Allow-Methods", "GET, POST, PATCH, OPTIONS")
            .with_header(
                "Access-Control-Allow-Headers",
                "Authorization, Content-Type",
            );
        if allowed_origin.is_some() {
            response = response.with_header("Access-Control-Max-Age", "600");
        }
        return http::write_response(&mut stream, &response, allowed_origin);
    }

    let response = match http::read_body(&mut reader, head) {
        Ok(request) => match dispatch(state, &request) {
            Ok(response) => response,
            Err(err) => err.to_response(),
        },
        Err(err) => err.to_response(),
    };
    http::write_response(&mut stream, &response, allowed_origin)
}

fn dispatch(state: &AppState, request: &Request) -> Result<Response, ApiError> {
    let not_found = || ApiError::not_found("Endpoint tidak ditemukan.");
    let Some(rest) = request.path.strip_prefix("/api/v1") else {
        return Err(not_found());
    };
    if !rest.is_empty() && !rest.starts_with('/') {
        return Err(not_found());
    }
    let segments: Vec<&str> = if rest.is_empty() {
        Vec::new()
    } else {
        rest.trim_start_matches('/').split('/').collect()
    };

    match (request.method.as_str(), segments.as_slice()) {
        ("GET", ["health"]) => Ok(catalog::health(state)),
        ("GET", ["store-categories"]) => catalog::store_categories(state, request),
        ("POST", ["auth", "register"]) => auth::register(state, request),
        ("POST", ["auth", "login"]) => auth::login(state, request),
        ("POST", ["auth", "logout"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            auth::logout(&mut client, &auth)
        }
        ("GET", ["auth", "me"]) => {
            let (_client, auth) = handlers::require_auth(state, request)?;
            Ok(auth::me(&auth))
        }
        ("GET", ["dashboard"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            dashboard::dashboard(&mut client, &auth)
        }
        ("GET", ["products"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            products::list(&mut client, &auth, request)
        }
        ("POST", ["products"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            products::create(&mut client, &auth, request)
        }
        ("GET", ["products", id]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            products::detail(&mut client, &auth, id)
        }
        ("PATCH", ["products", id]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            products::update(&mut client, &auth, id, request)
        }
        ("GET", ["inventory"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            inventory::list_inventory(&mut client, &auth, request)
        }
        ("POST", ["inventory", product_id, "movements"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            inventory::create_movement(&mut client, &auth, product_id, request)
        }
        ("GET", ["inventory", product_id, "movements"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            inventory::list_movements(&mut client, &auth, product_id, request)
        }
        ("GET", ["orders"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            orders::list(&mut client, &auth, request)
        }
        ("POST", ["orders"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            orders::create(&mut client, &auth, request)
        }
        ("GET", ["orders", id]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            orders::detail(&mut client, &auth, id)
        }
        ("PATCH", ["orders", id]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            orders::update(&mut client, &auth, id, request)
        }
        ("GET", ["qc-sops"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            qc::list_sops(&mut client, &auth, request)
        }
        ("POST", ["qc-sops"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            qc::create_sop(&mut client, &auth, request)
        }
        ("GET", ["qc-sops", id]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            qc::sop_detail(&mut client, &auth, id)
        }
        ("PATCH", ["qc-sops", id]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            qc::update_sop(&mut client, &auth, id, request)
        }
        ("GET", ["qc-inspections"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            qc::list_inspections(&mut client, &auth, request)
        }
        ("POST", ["qc-inspections"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            qc::create_inspection(&mut client, &auth, request)
        }
        ("GET", ["qc-inspections", id]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            qc::inspection_detail(&mut client, &auth, id)
        }
        ("PATCH", ["qc-inspections", id]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            qc::update_inspection(&mut client, &auth, id, request)
        }
        ("POST", ["qc-inspections", id, "reinspect"]) => {
            let (mut client, auth) = handlers::require_auth(state, request)?;
            qc::reinspect(&mut client, &auth, id)
        }
        _ => Err(not_found()),
    }
}
