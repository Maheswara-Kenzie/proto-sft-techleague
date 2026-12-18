//! Entrypoint backend TechLeague (native Rust, std-first).

#![forbid(unsafe_code)]

use std::process::ExitCode;

use tech_league_backend::api::{AppState, Server};
use tech_league_backend::{auth, config::Config, db, logging};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            logging::error("startup", &format!("gagal memulai server: {err}"));
            eprintln!("Gagal memulai {}: {err}", env!("CARGO_PKG_NAME"));
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    logging::init(config.log_level);

    let mut client =
        db::connect_with_tls(&config.database_url, config.database_ssl_root_cert.as_deref())?;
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
    let state = AppState::from_config(&config)?;
    let server = Server::bind(config.bind_addr, state)?;
    server.serve()?;
    Ok(())
}
