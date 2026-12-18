//! Entrypoint backend TechLeague (native Rust, std-first).

#![forbid(unsafe_code)]

use std::process::ExitCode;

use tech_league_backend::api::Server;
use tech_league_backend::{config::Config, db};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Gagal memulai {}: {err}", env!("CARGO_PKG_NAME"));
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    let mut client = db::connect(&config.database_url)?;
    let status = db::verify_schema(&mut client)?;

    if !status.is_ready() {
        return Err(format!(
            "skema database belum siap: {}/{} tabel inti ditemukan, {} kategori (terapkan migrasi di backend/migrations/ lebih dulu)",
            status.tables_found, status.tables_expected, status.categories
        )
        .into());
    }

    println!(
        "{} terhubung ke PostgreSQL ({} tabel inti, {} kategori)",
        env!("CARGO_PKG_NAME"),
        status.tables_found,
        status.categories
    );

    let server = Server::bind(config.bind_addr, config.database_url)?;
    server.serve()?;
    Ok(())
}
