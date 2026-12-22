use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn isolated_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("techleague-smoke-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("buat direktori temp");
    dir
}

#[test]
fn binary_reports_missing_database_url() {
    let dir = isolated_dir("missing-url");
    let output = Command::new(env!("CARGO_BIN_EXE_tech-league-backend"))
        .current_dir(&dir)
        .env_remove("DATABASE_URL")
        .output()
        .expect("binary seharusnya bisa dijalankan");
    let _ = fs::remove_dir_all(&dir);

    assert!(
        !output.status.success(),
        "tanpa DATABASE_URL binary harus keluar dengan status gagal"
    );

    let stderr = String::from_utf8(output.stderr).expect("stderr harus UTF-8");
    assert!(
        stderr.contains("DATABASE_URL"),
        "stderr harus menyebut DATABASE_URL, dapat: {stderr:?}"
    );
}

#[test]
fn binary_reports_database_failure_without_panicking_inside_tokio_runtime() {
    let dir = isolated_dir("db-failure");
    let output = Command::new(env!("CARGO_BIN_EXE_tech-league-backend"))
        .current_dir(&dir)
        .env("DATABASE_URL", "postgres://postgres@127.0.0.1:1/toko")
        .env("JWT_SECRET", "test-only-jwt-secret-0123456789abcdef")
        .env("HOST", "127.0.0.1")
        .env("PORT", "0")
        .output()
        .expect("binary seharusnya bisa dijalankan");
    let _ = fs::remove_dir_all(&dir);

    assert!(
        !output.status.success(),
        "tanpa database yang dapat dijangkau binary harus gagal"
    );
    let stderr = String::from_utf8(output.stderr).expect("stderr harus UTF-8");
    assert!(
        !stderr.contains("panicked"),
        "startup tidak boleh panik di dalam runtime: {stderr:?}"
    );
    assert!(
        stderr.contains("gagal terhubung ke PostgreSQL"),
        "stderr harus melaporkan kegagalan koneksi database: {stderr:?}"
    );
}
