use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use tech_league_backend::api::AppState;
use tech_league_backend::api::router::build_router;
use tech_league_backend::auth::JwtService;

const UNREACHABLE_DB: &str = "postgres://postgres@127.0.0.1:1/toko";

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

fn request(addr: SocketAddr, method: &str, path: &str) -> (u16, String, String) {
    let raw = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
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
    let (head, body) = text.split_once("\r\n\r\n").expect("response terpisah");
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|value| value.parse().ok())
        .expect("status numerik");
    let content_type = head
        .lines()
        .skip(1)
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("content-type")
                .then(|| value.trim().to_owned())
        })
        .unwrap_or_default();
    (status, content_type, body.to_owned())
}

#[test]
fn get_health_returns_200_json_without_auth() {
    let server = TestServer::start();
    let (status, content_type, body) = request(server.addr, "GET", "/health");
    assert_eq!(status, 200, "body: {body}");
    assert!(
        content_type.starts_with("application/json"),
        "content-type: {content_type}"
    );
    let json: Value = serde_json::from_str(&body).expect("body JSON valid");
    assert_eq!(json, json!({ "status": "ok" }));
}

#[test]
fn unknown_route_returns_404_and_server_stays_up() {
    let server = TestServer::start();
    let (status, _, _) = request(server.addr, "GET", "/invalid-route");
    assert_eq!(status, 404);
    let (status, _, body) = request(server.addr, "GET", "/health");
    assert_eq!(status, 200, "body: {body}");
}

#[test]
fn post_health_returns_405_and_server_stays_up() {
    let server = TestServer::start();
    let (status, _, _) = request(server.addr, "POST", "/health");
    assert_eq!(status, 405);
    let (status, _, body) = request(server.addr, "GET", "/health");
    assert_eq!(status, 200, "body: {body}");
}
