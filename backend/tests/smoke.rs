use std::process::Command;

#[test]
fn binary_reports_missing_database_url() {
    let output = Command::new(env!("CARGO_BIN_EXE_tech-league-backend"))
        .env_remove("DATABASE_URL")
        .output()
        .expect("binary seharusnya bisa dijalankan");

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
