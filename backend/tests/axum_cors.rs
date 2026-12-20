//! Integration test CORS router Axum (AXUM-06): origin persis, credentials, preflight.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tech_league_backend::api::AppState;
use tech_league_backend::api::router::build_router;
use tech_league_backend::auth::JwtService;

const UNREACHABLE_DB: &str = "postgres://postgres@127.0.0.1:1/toko";
const ALLOWED_ORIGIN: &str = "http://localhost:5173";

struct TestServer {
    addr: SocketAddr,
    shutdown: Option<mpsc::Sender<()>>,
    thread: Option<thread::JoinHandle<()>>,
}

impl TestServer {
    fn start() -> Self {
        let jwt = JwtService::ephemeral(3600).expect("JWT test");
        let app = build_router(AppState::new(UNREACHABLE_DB, jwt));
        let (addr_tx, addr_rx) = mpsc::channel();
        let (shutdown_tx, shutdown_rx) = mpsc::channel::<()>();
        let handle = thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime test");
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                    .await
                    .expect("bind port test");
                addr_tx
                    .send(listener.local_addr().expect("alamat listener"))
                    .expect("kirim alamat");
                let shutdown = async move {
                    let _ = tokio::task::spawn_blocking(move || {
                        let _ = shutdown_rx.recv();
                    })
                    .await;
                };
                axum::serve(
                    listener,
                    app.into_make_service_with_connect_info::<SocketAddr>(),
                )
                .with_graceful_shutdown(shutdown)
                .await
                .expect("server test berhenti tanpa error");
            });
        });
        let addr = addr_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("server test siap");
        Self {
            addr,
            shutdown: Some(shutdown_tx),
            thread: Some(handle),
        }
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

fn request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
) -> (u16, HashMap<String, String>) {
    let mut raw = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    for (name, value) in headers {
        raw.push_str(&format!("{name}: {value}\r\n"));
    }
    raw.push_str("Content-Length: 0\r\n\r\n");
    let mut stream = TcpStream::connect(addr).expect("koneksi ke server test");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("set timeout");
    stream
        .write_all(raw.as_bytes())
        .expect("kirim request test");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).expect("baca response");
    let text = String::from_utf8(response).expect("response UTF-8");
    let (head, _) = text.split_once("\r\n\r\n").expect("response terpisah");
    let mut lines = head.lines();
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|value| value.parse().ok())
        .expect("status numerik");
    let parsed = lines
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        })
        .collect();
    (status, parsed)
}

#[test]
fn preflight_allows_configured_origin_with_credentials() {
    let server = TestServer::start();
    let (status, headers) = request(
        server.addr,
        "OPTIONS",
        "/api/v1/auth/login",
        &[
            ("Origin", ALLOWED_ORIGIN),
            ("Access-Control-Request-Method", "POST"),
            (
                "Access-Control-Request-Headers",
                "authorization, content-type",
            ),
        ],
    );
    assert_eq!(status, 204);
    assert_eq!(
        headers
            .get("access-control-allow-origin")
            .map(String::as_str),
        Some(ALLOWED_ORIGIN)
    );
    assert_eq!(
        headers
            .get("access-control-allow-credentials")
            .map(String::as_str),
        Some("true")
    );
    assert!(
        headers
            .get("access-control-allow-methods")
            .is_some_and(|value| value.contains("POST") && value.contains("PATCH"))
    );
    assert_eq!(
        headers
            .get("access-control-allow-headers")
            .map(String::as_str),
        Some("authorization, content-type")
    );
    assert_eq!(headers.get("vary").map(String::as_str), Some("Origin"));
}

#[test]
fn preflight_rejects_unlisted_origin_without_wildcard() {
    let server = TestServer::start();
    let (status, headers) = request(
        server.addr,
        "OPTIONS",
        "/api/v1/auth/login",
        &[
            ("Origin", "https://evil.example"),
            ("Access-Control-Request-Method", "POST"),
        ],
    );
    assert_eq!(status, 403);
    assert!(!headers.contains_key("access-control-allow-origin"));
}

#[test]
fn actual_request_gets_cors_headers_only_for_allowed_origin() {
    let server = TestServer::start();

    let (status, headers) = request(server.addr, "GET", "/health", &[("Origin", ALLOWED_ORIGIN)]);
    assert_eq!(status, 200);
    assert_eq!(
        headers
            .get("access-control-allow-origin")
            .map(String::as_str),
        Some(ALLOWED_ORIGIN)
    );
    assert_eq!(
        headers
            .get("access-control-allow-credentials")
            .map(String::as_str),
        Some("true")
    );

    let (status, headers) = request(
        server.addr,
        "GET",
        "/health",
        &[("Origin", "https://evil.example")],
    );
    assert_eq!(status, 200);
    assert!(!headers.contains_key("access-control-allow-origin"));
}

#[test]
fn production_allowed_origins_reject_dev_origin() {
    let jwt = JwtService::ephemeral(3600).expect("JWT test");
    let state = AppState::new(UNREACHABLE_DB, jwt)
        .with_allowed_origins(vec!["https://app.example".to_owned()]);
    let app = build_router(state);
    let (addr_tx, addr_rx) = mpsc::channel();
    let (shutdown_tx, shutdown_rx) = mpsc::channel::<()>();
    let handle = thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime test");
        runtime.block_on(async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("bind port test");
            addr_tx
                .send(listener.local_addr().expect("alamat listener"))
                .expect("kirim alamat");
            let shutdown = async move {
                let _ = tokio::task::spawn_blocking(move || {
                    let _ = shutdown_rx.recv();
                })
                .await;
            };
            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(shutdown)
            .await
            .expect("server test berhenti tanpa error");
        });
    });
    let addr = addr_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("server test siap");

    let (status, headers) = request(
        addr,
        "OPTIONS",
        "/api/v1/auth/refresh",
        &[
            ("Origin", "https://app.example"),
            ("Access-Control-Request-Method", "POST"),
            ("Access-Control-Request-Headers", "authorization"),
        ],
    );
    assert_eq!(status, 204);
    assert_eq!(
        headers
            .get("access-control-allow-origin")
            .map(String::as_str),
        Some("https://app.example")
    );

    let (status, headers) = request(
        addr,
        "OPTIONS",
        "/api/v1/auth/refresh",
        &[
            ("Origin", ALLOWED_ORIGIN),
            ("Access-Control-Request-Method", "POST"),
        ],
    );
    assert_eq!(status, 403);
    assert!(!headers.contains_key("access-control-allow-origin"));

    let _ = shutdown_tx.send(());
    let _ = handle.join();
}
