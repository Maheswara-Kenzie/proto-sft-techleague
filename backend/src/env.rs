//! Pemuatan file `.env` untuk pengembangan lokal.
//!
//! Environment variable proses selalu menang; isi `.env` hanya mengisi variabel yang belum
//! ada. File dicari dari working directory lalu naik ke parent, sehingga `cargo run` dari
//! `backend/` memuat `backend/.env` dan `cargo run` dari root repo memuat `.env` root.

use std::env;
use std::fmt;
use std::path::{Path, PathBuf};

const DOTENV_FILE_NAME: &str = ".env";

/// Error sanitasi saat memuat `.env`; isi baris yang gagal tidak pernah ditampilkan.
#[derive(Debug, PartialEq, Eq)]
pub enum DotenvError {
    InvalidLine { path: PathBuf, line: usize },
    InvalidFormat { path: PathBuf },
    Io { path: PathBuf, message: String },
    Search(String),
}

impl fmt::Display for DotenvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLine { path, line } => write!(
                f,
                "file {} baris {line} tidak valid (format wajib KEY=VALUE)",
                path.display()
            ),
            Self::InvalidFormat { path } => write!(
                f,
                "file {} tidak valid (format wajib KEY=VALUE)",
                path.display()
            ),
            Self::Io { path, message } => {
                write!(f, "gagal membaca file {}: {message}", path.display())
            }
            Self::Search(message) => write!(f, "gagal mencari file .env: {message}"),
        }
    }
}

impl std::error::Error for DotenvError {}

/// Cari `.env` terdekat dari working directory lalu muat tanpa menimpa env proses.
///
/// Mengembalikan path file yang dimuat, atau `None` bila tidak ditemukan.
pub fn load_dotenv() -> Result<Option<PathBuf>, DotenvError> {
    let cwd = env::current_dir().map_err(|err| DotenvError::Search(err.to_string()))?;
    let Some(path) = find_dotenv(&cwd) else {
        return Ok(None);
    };
    load_dotenv_from(&path)?;
    Ok(Some(path))
}

/// Muat file `.env` tertentu tanpa menimpa variabel yang sudah ada di environment.
pub fn load_dotenv_from(path: &Path) -> Result<(), DotenvError> {
    dotenvy::from_path(path).map_err(|err| map_error(path, err))
}

fn find_dotenv(start: &Path) -> Option<PathBuf> {
    let mut current = Some(start);
    while let Some(dir) = current {
        let candidate = dir.join(DOTENV_FILE_NAME);
        if candidate.is_file() {
            return Some(candidate);
        }
        current = dir.parent();
    }
    None
}

fn map_error(path: &Path, err: dotenvy::Error) -> DotenvError {
    match err {
        dotenvy::Error::LineParse(_, line) => DotenvError::InvalidLine {
            path: path.to_path_buf(),
            line,
        },
        dotenvy::Error::Io(io_err) => DotenvError::Io {
            path: path.to_path_buf(),
            message: io_err.to_string(),
        },
        // EnvVar error bisa memuat nilai; jangan teruskan detailnya.
        _ => DotenvError::InvalidFormat {
            path: path.to_path_buf(),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = env::temp_dir().join(format!(
            "techleague-dotenv-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("buat temp dir");
        dir
    }

    fn unique_key(suffix: &str) -> String {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        format!(
            "TECHLEAGUE_DOTENV_TEST_{}_{id}_{suffix}",
            std::process::id()
        )
        .to_ascii_uppercase()
    }

    #[test]
    fn loads_values_from_file() {
        let dir = temp_dir("load");
        let key = unique_key("LOAD");
        let path = dir.join(".env");
        fs::write(&path, format!("{key}=nilai-uji\n")).expect("tulis .env");

        load_dotenv_from(&path).expect("muat .env");
        assert_eq!(env::var(&key).as_deref(), Ok("nilai-uji"));
        fs::remove_dir_all(&dir).expect("hapus temp dir");
    }

    #[test]
    fn existing_environment_is_not_overridden() {
        let dir = temp_dir("precedence");
        let key = unique_key("PRECEDENCE");
        let first = dir.join("first.env");
        let second = dir.join("second.env");
        fs::write(&first, format!("{key}=pertama\n")).expect("tulis first.env");
        fs::write(&second, format!("{key}=kedua\n")).expect("tulis second.env");

        load_dotenv_from(&first).expect("muat first.env");
        load_dotenv_from(&second).expect("muat second.env");
        assert_eq!(env::var(&key).as_deref(), Ok("pertama"));
        fs::remove_dir_all(&dir).expect("hapus temp dir");
    }

    #[test]
    fn find_dotenv_prefers_nearest_ancestor() {
        let dir = temp_dir("search");
        let nested = dir.join("a").join("b");
        fs::create_dir_all(&nested).expect("buat nested dir");
        let root_file = dir.join(".env");
        let nested_file = dir.join("a").join(".env");
        fs::write(&root_file, "A=1\n").expect("tulis root .env");
        fs::write(&nested_file, "A=2\n").expect("tulis nested .env");

        assert_eq!(find_dotenv(&nested), Some(nested_file));
        fs::remove_dir_all(&dir).expect("hapus temp dir");
    }

    #[test]
    fn find_dotenv_returns_none_when_no_file_in_tree() {
        let dir = temp_dir("missing");
        let nested = dir.join("a").join("b");
        fs::create_dir_all(&nested).expect("buat nested dir");

        let ancestor_has_env = dir
            .ancestors()
            .any(|ancestor| ancestor.join(DOTENV_FILE_NAME).is_file());
        if !ancestor_has_env {
            assert_eq!(find_dotenv(&nested), None);
        }
        fs::remove_dir_all(&dir).expect("hapus temp dir");
    }

    #[test]
    fn malformed_line_is_rejected_without_leaking_content() {
        let dir = temp_dir("invalid");
        let path = dir.join(".env");
        fs::write(&path, "BUKAN_BARIS_VALID rahasia-sekali\n").expect("tulis .env");

        let err = load_dotenv_from(&path).expect_err("harus gagal");
        let rendered = err.to_string();
        assert!(matches!(err, DotenvError::InvalidLine { .. }));
        assert!(!rendered.contains("rahasia-sekali"), "bocor: {rendered}");
        fs::remove_dir_all(&dir).expect("hapus temp dir");
    }
}
