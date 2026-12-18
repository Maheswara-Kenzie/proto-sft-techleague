//! Konfigurasi aplikasi dari environment variable.

use std::env;
use std::fmt;
use std::net::{SocketAddr, ToSocketAddrs};

pub const DEFAULT_HOST: &str = "127.0.0.1";
pub const DEFAULT_PORT: u16 = 8080;

/// Konfigurasi runtime. `Debug` menyamarkan kredensial di `database_url`.
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: SocketAddr,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &redact_database_url(&self.database_url))
            .field("bind_addr", &self.bind_addr)
            .finish()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    MissingDatabaseUrl,
    InvalidPort(String),
    InvalidBindAddress(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingDatabaseUrl => write!(f, "DATABASE_URL wajib diisi"),
            Self::InvalidPort(raw) => {
                write!(f, "PORT tidak valid: {raw:?} (harus angka 0-65535)")
            }
            Self::InvalidBindAddress(addr) => write!(f, "alamat bind tidak valid: {addr}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Baca `DATABASE_URL` (wajib), `HOST` (default `127.0.0.1`), `PORT` (default `8080`).
    pub fn from_env() -> Result<Self, ConfigError> {
        let database_url = env::var("DATABASE_URL").ok();
        let host = env::var("HOST").ok();
        let port = env::var("PORT").ok();
        Self::from_values(database_url.as_deref(), host.as_deref(), port.as_deref())
    }

    pub fn from_values(
        database_url: Option<&str>,
        host: Option<&str>,
        port: Option<&str>,
    ) -> Result<Self, ConfigError> {
        let database_url = database_url
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(ConfigError::MissingDatabaseUrl)?
            .to_owned();

        let host = host
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(DEFAULT_HOST);

        let port = match port.map(str::trim).filter(|value| !value.is_empty()) {
            None => DEFAULT_PORT,
            Some(raw) => raw
                .parse::<u16>()
                .map_err(|_| ConfigError::InvalidPort(raw.to_owned()))?,
        };

        let bind_addr = (host, port)
            .to_socket_addrs()
            .map_err(|_| ConfigError::InvalidBindAddress(format!("{host}:{port}")))?
            .next()
            .ok_or_else(|| ConfigError::InvalidBindAddress(format!("{host}:{port}")))?;

        Ok(Self {
            database_url,
            bind_addr,
        })
    }
}

/// Samarkan password pada URL PostgreSQL agar aman ditampilkan di log/error.
pub fn redact_database_url(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        // Format key=value (libpq) bisa memuat password; jangan tampilkan apa pun.
        return "<disamarkan>".to_owned();
    };
    let Some((userinfo, host)) = rest.rsplit_once('@') else {
        return url.to_owned();
    };
    match userinfo.split_once(':') {
        Some((user, _)) => format!("{scheme}://{user}:***@{host}"),
        None => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_database_url_is_rejected() {
        assert_eq!(
            Config::from_values(None, None, None),
            Err(ConfigError::MissingDatabaseUrl)
        );
        assert_eq!(
            Config::from_values(Some("   "), None, None),
            Err(ConfigError::MissingDatabaseUrl)
        );
    }

    #[test]
    fn uses_default_host_and_port() {
        let config = Config::from_values(Some("postgres://u:p@localhost/db"), None, None)
            .expect("config valid");
        assert_eq!(config.bind_addr, "127.0.0.1:8080".parse().expect("addr"));
    }

    #[test]
    fn parses_custom_host_and_port() {
        let config = Config::from_values(
            Some(" postgres://localhost/db "),
            Some(" 0.0.0.0 "),
            Some(" 9090 "),
        )
        .expect("config valid");
        assert_eq!(config.bind_addr, "0.0.0.0:9090".parse().expect("addr"));
        assert_eq!(config.database_url, "postgres://localhost/db");
    }

    #[test]
    fn rejects_invalid_port() {
        assert_eq!(
            Config::from_values(Some("postgres://localhost/db"), None, Some("abc")),
            Err(ConfigError::InvalidPort("abc".to_owned()))
        );
        assert_eq!(
            Config::from_values(Some("postgres://localhost/db"), None, Some("70000")),
            Err(ConfigError::InvalidPort("70000".to_owned()))
        );
    }

    #[test]
    fn rejects_invalid_bind_address() {
        let result = Config::from_values(
            Some("postgres://localhost/db"),
            Some("host dengan spasi"),
            Some("8080"),
        );
        assert!(matches!(result, Err(ConfigError::InvalidBindAddress(_))));
    }

    #[test]
    fn debug_output_redacts_password() {
        let config = Config::from_values(
            Some("postgresql://mey:rahasia@db.internal:5432/toko"),
            None,
            None,
        )
        .expect("config valid");
        let debug = format!("{config:?}");
        assert!(!debug.contains("rahasia"), "password bocor: {debug}");
        assert!(debug.contains("mey:***@db.internal:5432/toko"));
    }

    #[test]
    fn redacts_key_value_connection_strings() {
        assert_eq!(
            redact_database_url("host=localhost password=rahasia dbname=toko"),
            "<disamarkan>"
        );
    }
}
