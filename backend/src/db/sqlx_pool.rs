//! Connection pool PostgreSQL asinkron berbasis SQLx (AXUM-05).
//!
//! Koneksi selalu memakai TLS dengan verifikasi sertifikat dan hostname
//! (`PgSslMode::VerifyFull` via rustls); tidak ada fallback ke koneksi tanpa TLS.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use sqlx::pool::PoolConnection;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};
use sqlx::{PgPool, Postgres};

use crate::config::{
    Config, DEFAULT_DATABASE_ACQUIRE_TIMEOUT_MS, DEFAULT_DATABASE_POOL_SIZE, redact_database_url,
};

pub const DEFAULT_POOL_SIZE: usize = DEFAULT_DATABASE_POOL_SIZE;
pub const DEFAULT_ACQUIRE_TIMEOUT_MS: u64 = DEFAULT_DATABASE_ACQUIRE_TIMEOUT_MS;
pub const MAX_POOL_SIZE: usize = 64;
const MAX_ERROR_DETAIL_CHARS: usize = 320;

/// Error konfigurasi/koneksi pool SQLx. Pesan tidak pernah memuat kredensial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlxPoolError {
    MissingDatabaseUrl,
    InvalidDatabaseUrl,
    InsecureSslMode,
    MissingRootCertificate,
    RootCertificateNotFound { path: PathBuf },
    InvalidRootCertificate { path: PathBuf, detail: String },
    InvalidPoolSize(usize),
    InvalidAcquireTimeout(Duration),
    AcquireTimeout(Duration),
    PoolClosed,
    Tls(String),
    Connect(String),
    Acquire(String),
    HealthCheck(String),
}

impl fmt::Display for SqlxPoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingDatabaseUrl => {
                write!(f, "DATABASE_URL wajib diisi untuk koneksi SQLx")
            }
            Self::InvalidDatabaseUrl => write!(
                f,
                "DATABASE_URL tidak valid (gunakan format URL PostgreSQL, mis. postgres://user:pass@host:5432/db)"
            ),
            Self::InsecureSslMode => write!(
                f,
                "sslmode=disable tidak diizinkan; koneksi SQLx wajib memakai TLS"
            ),
            Self::MissingRootCertificate => write!(
                f,
                "DATABASE_SSL_ROOT_CERT wajib diisi (path sertifikat CA, mis. cert/prod-ca-2021.crt)"
            ),
            Self::RootCertificateNotFound { path } => {
                write!(
                    f,
                    "sertifikat CA database tidak ditemukan: {}",
                    path.display()
                )
            }
            Self::InvalidRootCertificate { path, detail } => write!(
                f,
                "sertifikat CA database tidak valid ({}): {detail}",
                path.display()
            ),
            Self::InvalidPoolSize(size) => write!(
                f,
                "DATABASE_POOL_SIZE tidak valid: {size} (harus 1-{MAX_POOL_SIZE})"
            ),
            Self::InvalidAcquireTimeout(timeout) => write!(
                f,
                "DATABASE_ACQUIRE_TIMEOUT_MS tidak valid: {} ms (harus lebih dari 0)",
                timeout.as_millis()
            ),
            Self::AcquireTimeout(timeout) => write!(
                f,
                "waktu tunggu koneksi database habis setelah {} ms",
                timeout.as_millis()
            ),
            Self::PoolClosed => write!(f, "pool database sudah ditutup"),
            Self::Tls(detail) => write!(f, "TLS database gagal: {detail}"),
            Self::Connect(detail) => write!(f, "koneksi database gagal: {detail}"),
            Self::Acquire(detail) => write!(f, "gagal mengambil koneksi dari pool: {detail}"),
            Self::HealthCheck(detail) => write!(f, "health check database gagal: {detail}"),
        }
    }
}

impl std::error::Error for SqlxPoolError {}

/// Konfigurasi pool SQLx. `Debug` menyamarkan kredensial `database_url`.
#[derive(Clone)]
pub struct SqlxPoolConfig {
    pub database_url: String,
    pub max_connections: usize,
    pub acquire_timeout: Duration,
    pub root_cert_path: PathBuf,
}

impl fmt::Debug for SqlxPoolConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqlxPoolConfig")
            .field("database_url", &redact_database_url(&self.database_url))
            .field("max_connections", &self.max_connections)
            .field("acquire_timeout", &self.acquire_timeout)
            .field("root_cert_path", &self.root_cert_path)
            .finish()
    }
}

impl SqlxPoolConfig {
    pub fn new(
        database_url: impl Into<String>,
        max_connections: usize,
        acquire_timeout: Duration,
        root_cert_path: impl Into<PathBuf>,
    ) -> Self {
        Self {
            database_url: database_url.into(),
            max_connections,
            acquire_timeout,
            root_cert_path: root_cert_path.into(),
        }
    }

    /// Ambil konfigurasi pool dari `Config` aplikasi; `DATABASE_SSL_ROOT_CERT` wajib.
    pub fn from_config(config: &Config) -> Result<Self, SqlxPoolError> {
        let root_cert_path = config
            .database_ssl_root_cert
            .clone()
            .ok_or(SqlxPoolError::MissingRootCertificate)?;
        let config = Self::new(
            config.database_url.trim(),
            config.database_pool_size,
            config.database_acquire_timeout,
            root_cert_path,
        );
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<(), SqlxPoolError> {
        if self.database_url.trim().is_empty() {
            return Err(SqlxPoolError::MissingDatabaseUrl);
        }
        if !(1..=MAX_POOL_SIZE).contains(&self.max_connections) {
            return Err(SqlxPoolError::InvalidPoolSize(self.max_connections));
        }
        if self.acquire_timeout.is_zero() {
            return Err(SqlxPoolError::InvalidAcquireTimeout(self.acquire_timeout));
        }
        Ok(())
    }
}

/// Cari file sertifikat CA: coba path relatif working directory, lalu relatif
/// terhadap folder backend (`CARGO_MANIFEST_DIR`).
pub fn resolve_root_cert_path(path: &Path) -> Result<PathBuf, SqlxPoolError> {
    resolve_root_cert_path_with_manifest(path, Path::new(env!("CARGO_MANIFEST_DIR")))
}

fn resolve_root_cert_path_with_manifest(
    path: &Path,
    manifest_dir: &Path,
) -> Result<PathBuf, SqlxPoolError> {
    let candidates = if path.is_absolute() {
        vec![path.to_path_buf()]
    } else {
        vec![path.to_path_buf(), manifest_dir.join(path)]
    };
    candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| SqlxPoolError::RootCertificateNotFound {
            path: path.to_path_buf(),
        })
}

fn read_and_validate_certificate(path: &Path) -> Result<Vec<u8>, SqlxPoolError> {
    let bytes = fs::read(path).map_err(|_| SqlxPoolError::RootCertificateNotFound {
        path: path.to_path_buf(),
    })?;
    validate_certificate_pem(&bytes).map_err(|detail| SqlxPoolError::InvalidRootCertificate {
        path: path.to_path_buf(),
        detail,
    })?;
    Ok(bytes)
}

fn validate_certificate_pem(bytes: &[u8]) -> Result<(), String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "file bukan teks PEM".to_owned())?;
    let mut rest = text;
    let mut found = false;
    while let Some(start) = rest.find("-----BEGIN CERTIFICATE-----") {
        let after = &rest[start + "-----BEGIN CERTIFICATE-----".len()..];
        let Some(end) = after.find("-----END CERTIFICATE-----") else {
            return Err("blok PEM CERTIFICATE tidak ditutup".to_owned());
        };
        let body: String = after[..end]
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect();
        if body.is_empty() {
            return Err("blok PEM CERTIFICATE kosong".to_owned());
        }
        let der = BASE64_STANDARD
            .decode(body)
            .map_err(|_| "base64 sertifikat tidak valid".to_owned())?;
        if der.len() < 64 || der[0] != 0x30 {
            return Err("DER sertifikat tidak valid".to_owned());
        }
        found = true;
        rest = &after[end + "-----END CERTIFICATE-----".len()..];
    }
    if !found {
        return Err("tidak ada blok PEM CERTIFICATE".to_owned());
    }
    Ok(())
}

fn extract_url_password(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("://")?;
    let (userinfo, _) = rest.rsplit_once('@')?;
    let (_, password) = userinfo.split_once(':')?;
    if password.is_empty() {
        None
    } else {
        Some(password.to_owned())
    }
}

/// Buang kredensial/URL koneksi dari detail error sebelum ditampilkan.
fn sanitize_detail(detail: &str, database_url: &str) -> String {
    let mut sanitized = detail
        .replace(database_url, &redact_database_url(database_url))
        .replace(database_url.trim(), &redact_database_url(database_url));
    if let Some(password) = extract_url_password(database_url) {
        sanitized = sanitized.replace(&password, "***");
    }
    let sanitized = sanitized.trim();
    if sanitized.chars().count() > MAX_ERROR_DETAIL_CHARS {
        let mut truncated: String = sanitized.chars().take(MAX_ERROR_DETAIL_CHARS).collect();
        truncated.push('…');
        truncated
    } else {
        sanitized.to_owned()
    }
}

fn prepare_connect_options(config: &SqlxPoolConfig) -> Result<PgConnectOptions, SqlxPoolError> {
    config.validate()?;
    let database_url = config.database_url.trim();
    let options =
        PgConnectOptions::from_str(database_url).map_err(|_| SqlxPoolError::InvalidDatabaseUrl)?;
    if matches!(options.get_ssl_mode(), PgSslMode::Disable) {
        return Err(SqlxPoolError::InsecureSslMode);
    }
    let cert_path = resolve_root_cert_path(&config.root_cert_path)?;
    let cert_pem = read_and_validate_certificate(&cert_path)?;
    Ok(options
        .ssl_mode(PgSslMode::VerifyFull)
        .ssl_root_cert_from_pem(cert_pem))
}

fn map_connect_error(
    err: sqlx::Error,
    database_url: &str,
    acquire_timeout: Duration,
) -> SqlxPoolError {
    match err {
        sqlx::Error::PoolTimedOut => SqlxPoolError::AcquireTimeout(acquire_timeout),
        sqlx::Error::PoolClosed => SqlxPoolError::PoolClosed,
        sqlx::Error::Tls(source) => {
            SqlxPoolError::Tls(sanitize_detail(&source.to_string(), database_url))
        }
        other => SqlxPoolError::Connect(sanitize_detail(&other.to_string(), database_url)),
    }
}

/// Pool SQLx (`sqlx::PgPool`) dengan TLS wajib dan error yang aman ditampilkan.
pub struct SqlxPool {
    pool: PgPool,
    database_url: String,
    acquire_timeout: Duration,
}

impl fmt::Debug for SqlxPool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqlxPool")
            .field("database_url", &redact_database_url(&self.database_url))
            .field("acquire_timeout", &self.acquire_timeout)
            .finish()
    }
}

impl SqlxPool {
    /// Buat pool dan buka koneksi awal (gagal cepat bila database/TLS tidak valid).
    pub async fn connect(config: SqlxPoolConfig) -> Result<Self, SqlxPoolError> {
        let options = prepare_connect_options(&config)?;
        let database_url = config.database_url.trim().to_owned();
        let acquire_timeout = config.acquire_timeout;
        let pool = PgPoolOptions::new()
            .max_connections(config.max_connections as u32)
            .acquire_timeout(acquire_timeout)
            .connect_with(options)
            .await
            .map_err(|err| map_connect_error(err, &database_url, acquire_timeout))?;
        Ok(Self {
            pool,
            database_url,
            acquire_timeout,
        })
    }

    /// Akses `sqlx::PgPool` untuk query aplikasi.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub fn acquire_timeout(&self) -> Duration {
        self.acquire_timeout
    }

    /// Ambil satu koneksi dari pool; timeout dipetakan ke `AcquireTimeout`.
    pub async fn acquire(&self) -> Result<PoolConnection<Postgres>, SqlxPoolError> {
        self.pool.acquire().await.map_err(|err| match err {
            sqlx::Error::PoolTimedOut => SqlxPoolError::AcquireTimeout(self.acquire_timeout),
            sqlx::Error::PoolClosed => SqlxPoolError::PoolClosed,
            sqlx::Error::Tls(source) => {
                SqlxPoolError::Tls(sanitize_detail(&source.to_string(), &self.database_url))
            }
            other => {
                SqlxPoolError::Acquire(sanitize_detail(&other.to_string(), &self.database_url))
            }
        })
    }

    /// Cek konektivitas nyata dengan `SELECT 1` melalui pool.
    pub async fn health_check(&self) -> Result<(), SqlxPoolError> {
        match sqlx::query_scalar::<_, i32>("SELECT 1")
            .fetch_one(&self.pool)
            .await
        {
            Ok(1) => Ok(()),
            Ok(other) => Err(SqlxPoolError::HealthCheck(format!(
                "SELECT 1 mengembalikan nilai tak terduga: {other}"
            ))),
            Err(sqlx::Error::PoolTimedOut) => {
                Err(SqlxPoolError::AcquireTimeout(self.acquire_timeout))
            }
            Err(sqlx::Error::PoolClosed) => Err(SqlxPoolError::PoolClosed),
            Err(sqlx::Error::Tls(source)) => Err(SqlxPoolError::Tls(sanitize_detail(
                &source.to_string(),
                &self.database_url,
            ))),
            Err(other) => Err(SqlxPoolError::HealthCheck(sanitize_detail(
                &other.to_string(),
                &self.database_url,
            ))),
        }
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DEFAULT_DATABASE_POOL_SIZE;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";
    const URL_WITH_PASSWORD: &str = "postgres://toko:rahasia-sekali@db.internal:5432/toko";

    fn config_with(overrides: &[(&str, &str)]) -> Result<Config, crate::config::ConfigError> {
        let mut values = std::collections::HashMap::new();
        values.insert("DATABASE_URL", URL_WITH_PASSWORD);
        values.insert("JWT_SECRET", SECRET);
        for (key, value) in overrides {
            values.insert(*key, *value);
        }
        Config::from_lookup(|name| values.get(name).map(|value| (*value).to_owned()))
    }

    fn valid_pem() -> String {
        let der = vec![0x30_u8; 96];
        format!(
            "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n",
            BASE64_STANDARD.encode(der)
        )
    }

    #[test]
    fn from_config_requires_certificate_env() {
        let config = config_with(&[]).expect("config valid");
        assert!(matches!(
            SqlxPoolConfig::from_config(&config),
            Err(SqlxPoolError::MissingRootCertificate)
        ));
    }

    #[test]
    fn from_config_maps_pool_settings() {
        let config = config_with(&[
            ("DATABASE_SSL_ROOT_CERT", "cert/prod-ca-2021.crt"),
            ("DATABASE_POOL_SIZE", "4"),
            ("DATABASE_ACQUIRE_TIMEOUT_MS", "2500"),
        ])
        .expect("config valid");
        let pool_config = SqlxPoolConfig::from_config(&config).expect("konfigurasi pool valid");
        assert_eq!(pool_config.database_url, URL_WITH_PASSWORD);
        assert_eq!(pool_config.max_connections, 4);
        assert_eq!(pool_config.acquire_timeout, Duration::from_millis(2_500));
        assert_eq!(
            pool_config.root_cert_path,
            PathBuf::from("cert/prod-ca-2021.crt")
        );
    }

    #[test]
    fn default_pool_constants_match_config() {
        assert_eq!(DEFAULT_POOL_SIZE, DEFAULT_DATABASE_POOL_SIZE);
        assert_eq!(DEFAULT_ACQUIRE_TIMEOUT_MS, 5_000);
    }

    #[test]
    fn rejects_incomplete_and_invalid_pool_config() {
        let empty = SqlxPoolConfig::new(
            "  ",
            DEFAULT_POOL_SIZE,
            Duration::from_secs(5),
            "cert/prod-ca-2021.crt",
        );
        assert_eq!(empty.validate(), Err(SqlxPoolError::MissingDatabaseUrl));

        let bad_size = SqlxPoolConfig::new(
            URL_WITH_PASSWORD,
            0,
            Duration::from_secs(5),
            "cert/prod-ca-2021.crt",
        );
        assert_eq!(bad_size.validate(), Err(SqlxPoolError::InvalidPoolSize(0)));

        let too_large = SqlxPoolConfig::new(
            URL_WITH_PASSWORD,
            MAX_POOL_SIZE + 1,
            Duration::from_secs(5),
            "cert/prod-ca-2021.crt",
        );
        assert_eq!(
            too_large.validate(),
            Err(SqlxPoolError::InvalidPoolSize(MAX_POOL_SIZE + 1))
        );

        let zero_timeout = SqlxPoolConfig::new(
            URL_WITH_PASSWORD,
            4,
            Duration::ZERO,
            "cert/prod-ca-2021.crt",
        );
        assert_eq!(
            zero_timeout.validate(),
            Err(SqlxPoolError::InvalidAcquireTimeout(Duration::ZERO))
        );
    }

    #[test]
    fn resolves_certificate_path_from_manifest_dir() {
        let resolved = resolve_root_cert_path(Path::new("migrations/README.md"))
            .expect("file relatif terhadap backend harus ditemukan");
        assert!(resolved.is_file());
        assert!(resolved.ends_with("migrations/README.md"));

        let unique = format!(
            "techleague-cert-resolve-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        );
        let manifest_dir = std::env::temp_dir().join(unique);
        let cert_file = manifest_dir.join("cert/uji.crt");
        fs::create_dir_all(cert_file.parent().expect("parent cert"))
            .expect("buat folder sertifikat uji");
        fs::write(&cert_file, b"uji").expect("tulis file sertifikat uji");
        let resolved =
            resolve_root_cert_path_with_manifest(Path::new("cert/uji.crt"), &manifest_dir)
                .expect("fallback ke manifest dir harus menemukan file");
        assert_eq!(resolved, cert_file);
        let _ = fs::remove_dir_all(&manifest_dir);

        let missing = resolve_root_cert_path(Path::new("cert/tidak-ada.crt"));
        assert_eq!(
            missing,
            Err(SqlxPoolError::RootCertificateNotFound {
                path: PathBuf::from("cert/tidak-ada.crt"),
            })
        );
    }

    #[test]
    fn validates_certificate_pem_shape() {
        assert!(validate_certificate_pem(valid_pem().as_bytes()).is_ok());
        assert!(validate_certificate_pem(b"").is_err());
        assert!(validate_certificate_pem(b"bukan sertifikat").is_err());
        assert!(
            validate_certificate_pem(
                b"-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----"
            )
            .is_err()
        );
        assert!(validate_certificate_pem(b"-----BEGIN CERTIFICATE-----\nAAAA").is_err());
    }

    #[test]
    fn prepare_rejects_invalid_url_ssl_mode_and_certificate() {
        let invalid_url = SqlxPoolConfig::new(
            "bukan-url-postgres",
            DEFAULT_POOL_SIZE,
            Duration::from_secs(5),
            "cert/prod-ca-2021.crt",
        );
        assert_eq!(
            prepare_connect_options(&invalid_url).map(|_| ()),
            Err(SqlxPoolError::InvalidDatabaseUrl)
        );

        let disable_ssl = SqlxPoolConfig::new(
            "postgres://toko:rahasia@db.internal:5432/toko?sslmode=disable",
            DEFAULT_POOL_SIZE,
            Duration::from_secs(5),
            "cert/prod-ca-2021.crt",
        );
        assert_eq!(
            prepare_connect_options(&disable_ssl).map(|_| ()),
            Err(SqlxPoolError::InsecureSslMode)
        );

        let missing_cert = SqlxPoolConfig::new(
            URL_WITH_PASSWORD,
            DEFAULT_POOL_SIZE,
            Duration::from_secs(5),
            "cert/tidak-ada.crt",
        );
        assert!(matches!(
            prepare_connect_options(&missing_cert),
            Err(SqlxPoolError::RootCertificateNotFound { .. })
        ));

        let invalid_cert = SqlxPoolConfig::new(
            URL_WITH_PASSWORD,
            DEFAULT_POOL_SIZE,
            Duration::from_secs(5),
            "migrations/README.md",
        );
        assert!(matches!(
            prepare_connect_options(&invalid_cert),
            Err(SqlxPoolError::InvalidRootCertificate { .. })
        ));
    }

    #[test]
    fn sanitizes_credentials_from_error_details() {
        let detail = format!("gagal konek ke {URL_WITH_PASSWORD} dengan password rahasia-sekali");
        let sanitized = sanitize_detail(&detail, URL_WITH_PASSWORD);
        assert!(!sanitized.contains("rahasia-sekali"), "bocor: {sanitized}");
        assert!(!sanitized.contains(URL_WITH_PASSWORD), "bocor: {sanitized}");
        assert!(sanitized.contains("toko:***@db.internal:5432/toko"));
    }

    #[test]
    fn debug_output_redacts_credentials() {
        let config = SqlxPoolConfig::new(
            URL_WITH_PASSWORD,
            DEFAULT_POOL_SIZE,
            Duration::from_secs(5),
            "cert/prod-ca-2021.crt",
        );
        let debug = format!("{config:?}");
        assert!(!debug.contains("rahasia-sekali"), "bocor: {debug}");
        assert!(debug.contains("toko:***@db.internal:5432/toko"));
    }
}
