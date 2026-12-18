//! Runner migrasi SQL berurutan dengan ledger `schema_migrations`.

#![forbid(unsafe_code)]

use std::env;
use std::process::ExitCode;

use tech_league_backend::db;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Migrasi gagal: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let database_url = env::var("DATABASE_URL")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .ok_or("DATABASE_URL wajib diisi")?;
    let root_cert = env::var("DATABASE_SSL_ROOT_CERT")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from);

    let mut client = db::connect_with_tls(&database_url, root_cert.as_deref())?;
    let applied = db::migrations::run_migrations(&mut client)?;
    if applied.is_empty() {
        println!(
            "Tidak ada migrasi baru (versi terbaru: {}).",
            db::migrations::latest_version()
        );
    } else {
        for version in &applied {
            println!("Menerapkan {version}");
        }
    }
    let status = db::verify_schema(&mut client)?;
    if !status.is_ready() {
        return Err(format!("skema database belum siap: {}", status.summary()).into());
    }
    println!("Skema siap: {}", status.summary());
    Ok(())
}
