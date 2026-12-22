//! Entrypoint backend TechLeague (native Rust, std-first).

#![forbid(unsafe_code)]

use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;

use tech_league_backend::api::{AppState, router};
use tech_league_backend::config::Config;
use tech_league_backend::db::sqlx_pool::{SqlxPool, SqlxPoolConfig};
use tech_league_backend::{auth, db, env, logging};

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            logging::error("startup", &format!("gagal memulai server: {err}"));
            eprintln!("Gagal memulai {}: {err}", env!("CARGO_PKG_NAME"));
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let dotenv_path = env::load_dotenv()?;
    let config = Config::from_env()?;
    logging::init(config.log_level);
    if let Some(path) = dotenv_path {
        logging::debug(
            "env",
            &format!("konfigurasi dimuat dari file {}", path.display()),
        );
    }

    let bind_addr = config.bind_addr;
    // Driver `postgres` sinkron membuat runtime Tokio internal sendiri; verifikasi
    // skema dijalankan di thread terpisah agar tidak panik di dalam runtime.
    let db_config = config.clone();
    tokio::task::spawn_blocking(move || verify_database(&db_config)).await??;

    // Pool SQLx bersama (AXUM-06); gagal startup bila TLS/koneksi database gagal.
    let pool_config = SqlxPoolConfig::from_config(&config)?;
    let sqlx_pool = SqlxPool::connect(pool_config).await?;
    sqlx_pool.health_check().await?;
    let state = AppState::from_config(&config, Arc::new(sqlx_pool))?;
    let app = router::build_router(state);

    let listener = tokio::net::TcpListener::bind(bind_addr).await?;
    let addr = listener.local_addr()?;
    logging::info(
        "http",
        &format!(
            "{} Axum server mendengarkan di http://{}",
            env!("CARGO_PKG_NAME"),
            addr
        ),
    );
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    logging::info("http", "sinyal berhenti diterima; server Axum berhenti");
}

fn verify_database(config: &Config) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut client = db::connect_with_tls(
        &config.database_url,
        config.database_ssl_root_cert.as_deref(),
    )?;
    let status = db::verify_schema(&mut client)?;

    if !status.is_ready() {
        return Err(format!(
            "skema database belum siap: {} (terapkan migrasi lewat `cargo run --bin migrate` atau psql di backend/migrations/)",
            status.summary()
        )
        .into());
    }
    logging::info(
        "db",
        &format!("terhubung ke PostgreSQL ({})", status.summary()),
    );
    drop(client);
    auth::warm_dummy_password_hash();
    Ok(())
}
