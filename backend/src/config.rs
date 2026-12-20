//! Konfigurasi aplikasi dari environment variable.

use std::env;
use std::fmt;
use std::net::{SocketAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::time::Duration;

use crate::logging::LogLevel;

pub const DEFAULT_HOST: &str = "127.0.0.1";
pub const DEFAULT_PORT: u16 = 8080;
pub const DEFAULT_ALLOWED_ORIGINS: [&str; 2] = ["http://localhost:5173", "http://127.0.0.1:5173"];
pub const MIN_JWT_SECRET_BYTES: usize = 32;
pub const DEFAULT_JWT_TTL_MINUTES: u64 = 15;
pub const DEFAULT_JWT_TTL_SECS: u64 = DEFAULT_JWT_TTL_MINUTES * 60;
pub const MAX_JWT_TTL_MINUTES: u64 = 24 * 60;
pub const DEFAULT_DATABASE_POOL_SIZE: usize = 8;
pub const DEFAULT_DATABASE_ACQUIRE_TIMEOUT_MS: u64 = 5_000;
pub const DEFAULT_HTTP_MAX_CONNECTIONS: usize = 64;
pub const DEFAULT_HTTP_QUEUE_SIZE: usize = 64;
pub const DEFAULT_AUTH_RATE_LIMIT_MAX: usize = 10;
pub const DEFAULT_AUTH_RATE_LIMIT_WINDOW_SECS: u64 = 60;
pub const DEFAULT_REFRESH_TOKEN_TTL_DAYS: u64 = 30;

/// Profil runtime untuk memisahkan default development dan aturan production.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnvironment {
    Development,
    Production,
}

impl AppEnvironment {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "development" => Some(Self::Development),
            "production" => Some(Self::Production),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Production => "production",
        }
    }
}

/// Konfigurasi runtime. `Debug` menyamarkan kredensial database dan JWT secret.
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: SocketAddr,
    pub app_env: AppEnvironment,
    pub jwt_secret: String,
    pub jwt_ttl_secs: u64,
    pub allowed_origins: Vec<String>,
    pub database_pool_size: usize,
    pub database_acquire_timeout: Duration,
    pub database_ssl_root_cert: Option<PathBuf>,
    pub http_max_connections: usize,
    pub http_queue_size: usize,
    pub auth_rate_limit_max: usize,
    pub auth_rate_limit_window_secs: u64,
    pub refresh_token_ttl_secs: u64,
    pub cookie_secure: bool,
    pub log_level: LogLevel,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &redact_database_url(&self.database_url))
            .field("bind_addr", &self.bind_addr)
            .field("app_env", &self.app_env)
            .field("jwt_secret", &"<disamarkan>")
            .field("jwt_ttl_secs", &self.jwt_ttl_secs)
            .field("allowed_origins", &self.allowed_origins)
            .field("database_pool_size", &self.database_pool_size)
            .field("database_acquire_timeout", &self.database_acquire_timeout)
            .field("database_ssl_root_cert", &self.database_ssl_root_cert)
            .field("http_max_connections", &self.http_max_connections)
            .field("http_queue_size", &self.http_queue_size)
            .field("auth_rate_limit_max", &self.auth_rate_limit_max)
            .field(
                "auth_rate_limit_window_secs",
                &self.auth_rate_limit_window_secs,
            )
            .field("refresh_token_ttl_secs", &self.refresh_token_ttl_secs)
            .field("cookie_secure", &self.cookie_secure)
            .field("log_level", &self.log_level)
            .finish()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    MissingDatabaseUrl,
    MissingJwtSecret,
    JwtSecretTooShort,
    InvalidPort(String),
    InvalidBindAddress(String),
    InvalidAppEnv(String),
    InvalidAllowedOrigin(String),
    MissingProductionAllowedOrigins,
    ProductionLoopbackOrigin(String),
    InsecureProductionCookie,
    InvalidPositiveInteger { name: &'static str, raw: String },
    InvalidBoolean { name: &'static str, raw: String },
    InvalidLogLevel(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingDatabaseUrl => write!(f, "DATABASE_URL wajib diisi"),
            Self::MissingJwtSecret => write!(f, "JWT_SECRET wajib diisi"),
            Self::JwtSecretTooShort => write!(
                f,
                "JWT_SECRET minimal {MIN_JWT_SECRET_BYTES} byte dan tidak boleh hanya spasi"
            ),
            Self::InvalidPort(raw) => {
                write!(f, "PORT tidak valid: {raw:?} (harus angka 0-65535)")
            }
            Self::InvalidBindAddress(addr) => write!(f, "alamat bind tidak valid: {addr}"),
            Self::InvalidAppEnv(raw) => write!(
                f,
                "APP_ENV tidak valid: {raw:?} (pilih development atau production)"
            ),
            Self::InvalidAllowedOrigin(origin) => write!(
                f,
                "ALLOWED_ORIGINS tidak valid: {origin:?} (gunakan origin http(s)://host[:port], bukan wildcard)"
            ),
            Self::MissingProductionAllowedOrigins => write!(
                f,
                "ALLOWED_ORIGINS wajib diisi eksplisit saat APP_ENV=production"
            ),
            Self::ProductionLoopbackOrigin(origin) => write!(
                f,
                "ALLOWED_ORIGINS production tidak boleh memakai origin localhost/loopback: {origin:?}"
            ),
            Self::InsecureProductionCookie => {
                write!(f, "COOKIE_SECURE wajib true saat APP_ENV=production")
            }
            Self::InvalidPositiveInteger { name, raw } => {
                write!(
                    f,
                    "{name} tidak valid: {raw:?} (harus bilangan bulat positif)"
                )
            }
            Self::InvalidBoolean { name, raw } => {
                write!(f, "{name} tidak valid: {raw:?} (gunakan true/false)")
            }
            Self::InvalidLogLevel(raw) => {
                write!(
                    f,
                    "LOG_LEVEL tidak valid: {raw:?} (pilih error/warn/info/debug)"
                )
            }
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Baca seluruh konfigurasi dari environment proses.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| env::var(name).ok())
    }

    /// Parser testable tanpa memutasi environment global.
    pub fn from_lookup<F>(lookup: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let database_url = lookup("DATABASE_URL")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .ok_or(ConfigError::MissingDatabaseUrl)?;

        let jwt_secret = lookup("JWT_SECRET").ok_or(ConfigError::MissingJwtSecret)?;
        if jwt_secret.len() < MIN_JWT_SECRET_BYTES || jwt_secret.trim().is_empty() {
            return Err(ConfigError::JwtSecretTooShort);
        }

        let host = lookup("HOST")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| DEFAULT_HOST.to_owned());

        let port = match lookup("PORT").map(|value| value.trim().to_owned()) {
            Some(raw) if !raw.is_empty() => raw
                .parse::<u16>()
                .map_err(|_| ConfigError::InvalidPort(raw))?,
            _ => DEFAULT_PORT,
        };

        let bind_addr = resolve_bind_addr(&host, port)?;
        let app_env = match lookup("APP_ENV").map(|value| value.trim().to_owned()) {
            Some(raw) if !raw.is_empty() => {
                AppEnvironment::parse(&raw).ok_or(ConfigError::InvalidAppEnv(raw))?
            }
            _ => AppEnvironment::Development,
        };
        let allowed_origins = parse_allowed_origins(lookup("ALLOWED_ORIGINS"), app_env)?;
        let jwt_ttl_minutes = parse_positive_u64(
            "JWT_TTL_MINUTES",
            lookup("JWT_TTL_MINUTES"),
            DEFAULT_JWT_TTL_MINUTES,
            1,
            MAX_JWT_TTL_MINUTES,
        )?;
        let database_pool_size = parse_positive_usize(
            "DATABASE_POOL_SIZE",
            lookup("DATABASE_POOL_SIZE"),
            DEFAULT_DATABASE_POOL_SIZE,
            1,
            64,
        )?;
        let database_acquire_timeout_ms = parse_positive_u64(
            "DATABASE_ACQUIRE_TIMEOUT_MS",
            lookup("DATABASE_ACQUIRE_TIMEOUT_MS"),
            DEFAULT_DATABASE_ACQUIRE_TIMEOUT_MS,
            100,
            120_000,
        )?;
        let http_max_connections = parse_positive_usize(
            "HTTP_MAX_CONNECTIONS",
            lookup("HTTP_MAX_CONNECTIONS"),
            DEFAULT_HTTP_MAX_CONNECTIONS,
            1,
            1_024,
        )?;
        let http_queue_size = parse_positive_usize(
            "HTTP_QUEUE_SIZE",
            lookup("HTTP_QUEUE_SIZE"),
            DEFAULT_HTTP_QUEUE_SIZE,
            1,
            4_096,
        )?;
        let auth_rate_limit_max = parse_positive_usize(
            "AUTH_RATE_LIMIT_MAX",
            lookup("AUTH_RATE_LIMIT_MAX"),
            DEFAULT_AUTH_RATE_LIMIT_MAX,
            1,
            10_000,
        )?;
        let auth_rate_limit_window_secs = parse_positive_u64(
            "AUTH_RATE_LIMIT_WINDOW_SECS",
            lookup("AUTH_RATE_LIMIT_WINDOW_SECS"),
            DEFAULT_AUTH_RATE_LIMIT_WINDOW_SECS,
            1,
            86_400,
        )?;
        let refresh_token_ttl_days = parse_positive_u64(
            "REFRESH_TOKEN_TTL_DAYS",
            lookup("REFRESH_TOKEN_TTL_DAYS"),
            DEFAULT_REFRESH_TOKEN_TTL_DAYS,
            1,
            365,
        )?;
        let cookie_secure = parse_bool("COOKIE_SECURE", lookup("COOKIE_SECURE"), false)?;
        if app_env == AppEnvironment::Production && !cookie_secure {
            return Err(ConfigError::InsecureProductionCookie);
        }
        let log_level = match lookup("LOG_LEVEL") {
            None => LogLevel::Info,
            Some(raw) => LogLevel::parse(&raw).ok_or(ConfigError::InvalidLogLevel(raw))?,
        };
        let database_ssl_root_cert = lookup("DATABASE_SSL_ROOT_CERT")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);

        Ok(Self {
            database_url,
            bind_addr,
            app_env,
            jwt_secret,
            jwt_ttl_secs: jwt_ttl_minutes * 60,
            allowed_origins,
            database_pool_size,
            database_acquire_timeout: Duration::from_millis(database_acquire_timeout_ms),
            database_ssl_root_cert,
            http_max_connections,
            http_queue_size,
            auth_rate_limit_max,
            auth_rate_limit_window_secs,
            refresh_token_ttl_secs: refresh_token_ttl_days * 24 * 60 * 60,
            cookie_secure,
            log_level,
        })
    }
}

fn resolve_bind_addr(host: &str, port: u16) -> Result<SocketAddr, ConfigError> {
    (host, port)
        .to_socket_addrs()
        .map_err(|_| ConfigError::InvalidBindAddress(format!("{host}:{port}")))?
        .next()
        .ok_or_else(|| ConfigError::InvalidBindAddress(format!("{host}:{port}")))
}

fn parse_allowed_origins(
    raw: Option<String>,
    app_env: AppEnvironment,
) -> Result<Vec<String>, ConfigError> {
    let Some(raw) = raw else {
        return default_allowed_origins(app_env);
    };
    let origins: Vec<String> = raw
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.trim_end_matches('/').to_owned())
        .collect();
    if origins.is_empty() {
        return default_allowed_origins(app_env);
    }
    for origin in &origins {
        if !is_valid_origin(origin) {
            return Err(ConfigError::InvalidAllowedOrigin(origin.clone()));
        }
        if app_env == AppEnvironment::Production && is_loopback_origin(origin) {
            return Err(ConfigError::ProductionLoopbackOrigin(origin.clone()));
        }
    }
    Ok(origins)
}

fn default_allowed_origins(app_env: AppEnvironment) -> Result<Vec<String>, ConfigError> {
    if app_env == AppEnvironment::Production {
        return Err(ConfigError::MissingProductionAllowedOrigins);
    }
    Ok(DEFAULT_ALLOWED_ORIGINS
        .iter()
        .map(|origin| (*origin).to_owned())
        .collect())
}

fn origin_host(origin: &str) -> Option<&str> {
    let rest = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))?;
    if rest.starts_with('[') {
        let end = rest.find(']')?;
        return Some(&rest[..=end]);
    }
    let authority = match rest.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => host,
        _ => rest,
    };
    (!authority.is_empty()).then_some(authority)
}

fn is_loopback_origin(origin: &str) -> bool {
    let Some(host) = origin_host(origin) else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    if matches!(host.as_str(), "localhost" | "0.0.0.0") {
        return true;
    }
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<std::net::IpAddr>()
        .is_ok_and(|ip| ip.is_loopback())
}

fn is_valid_origin(origin: &str) -> bool {
    if origin == "*" || origin.contains('*') || origin.chars().any(char::is_whitespace) {
        return false;
    }
    let Some(rest) = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
    else {
        return false;
    };
    if rest.is_empty() || rest.contains('/') || rest.contains('?') || rest.contains('#') {
        return false;
    }
    let authority = rest;
    if authority.starts_with(':') || authority.ends_with(':') {
        return false;
    }
    if let Some((host, port)) = authority.rsplit_once(':') {
        if host.is_empty() || host.contains(':') && !host.starts_with('[') {
            return false;
        }
        if !port.bytes().all(|byte| byte.is_ascii_digit()) || port.parse::<u16>().is_err() {
            return false;
        }
    }
    true
}

fn parse_positive_u64(
    name: &'static str,
    raw: Option<String>,
    default: u64,
    min: u64,
    max: u64,
) -> Result<u64, ConfigError> {
    let Some(raw) = raw.map(|value| value.trim().to_owned()) else {
        return Ok(default);
    };
    if raw.is_empty() {
        return Ok(default);
    }
    let value = raw
        .parse::<u64>()
        .map_err(|_| ConfigError::InvalidPositiveInteger {
            name,
            raw: raw.clone(),
        })?;
    if !(min..=max).contains(&value) {
        return Err(ConfigError::InvalidPositiveInteger { name, raw });
    }
    Ok(value)
}

fn parse_positive_usize(
    name: &'static str,
    raw: Option<String>,
    default: usize,
    min: usize,
    max: usize,
) -> Result<usize, ConfigError> {
    let parsed = parse_positive_u64(name, raw, default as u64, min as u64, max as u64)?;
    Ok(parsed as usize)
}

fn parse_bool(name: &'static str, raw: Option<String>, default: bool) -> Result<bool, ConfigError> {
    let Some(raw) = raw.map(|value| value.trim().to_owned()) else {
        return Ok(default);
    };
    if raw.is_empty() {
        return Ok(default);
    }
    match raw.to_ascii_lowercase().as_str() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(ConfigError::InvalidBoolean { name, raw }),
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
    use std::collections::HashMap;

    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";

    fn config_from(overrides: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let mut values = HashMap::new();
        values.insert("DATABASE_URL", "postgres://u:p@localhost/db");
        values.insert("JWT_SECRET", SECRET);
        for (key, value) in overrides {
            values.insert(*key, *value);
        }
        Config::from_lookup(|name| values.get(name).map(|value| (*value).to_owned()))
    }

    #[test]
    fn missing_database_url_is_rejected() {
        let result = Config::from_lookup(|name| match name {
            "JWT_SECRET" => Some(SECRET.to_owned()),
            _ => None,
        });
        assert_eq!(result, Err(ConfigError::MissingDatabaseUrl));
    }

    #[test]
    fn missing_or_short_jwt_secret_is_rejected() {
        let missing = Config::from_lookup(|name| match name {
            "DATABASE_URL" => Some("postgres://localhost/db".to_owned()),
            _ => None,
        });
        assert_eq!(missing, Err(ConfigError::MissingJwtSecret));

        let short = Config::from_lookup(|name| match name {
            "DATABASE_URL" => Some("postgres://localhost/db".to_owned()),
            "JWT_SECRET" => Some("pendek".to_owned()),
            _ => None,
        });
        assert_eq!(short, Err(ConfigError::JwtSecretTooShort));
    }

    #[test]
    fn uses_defaults() {
        let config = config_from(&[]).expect("config valid");
        assert_eq!(config.bind_addr, "127.0.0.1:8080".parse().expect("addr"));
        assert_eq!(config.app_env, AppEnvironment::Development);
        assert_eq!(config.jwt_ttl_secs, DEFAULT_JWT_TTL_SECS);
        assert_eq!(config.jwt_ttl_secs, 15 * 60);
        assert_eq!(config.allowed_origins.len(), 2);
        assert_eq!(config.http_max_connections, DEFAULT_HTTP_MAX_CONNECTIONS);
        assert_eq!(
            config.refresh_token_ttl_secs,
            DEFAULT_REFRESH_TOKEN_TTL_DAYS * 24 * 60 * 60
        );
        assert!(!config.cookie_secure);
        assert_eq!(config.log_level, LogLevel::Info);
    }

    #[test]
    fn parses_custom_values() {
        let config = config_from(&[
            ("DATABASE_URL", " postgres://localhost/db "),
            ("HOST", " 0.0.0.0 "),
            ("PORT", " 9090 "),
            (
                "ALLOWED_ORIGINS",
                "https://app.example, http://localhost:3000/",
            ),
            ("JWT_TTL_MINUTES", "45"),
            ("DATABASE_POOL_SIZE", "4"),
            ("REFRESH_TOKEN_TTL_DAYS", "7"),
            ("COOKIE_SECURE", "true"),
            ("LOG_LEVEL", "debug"),
        ])
        .expect("config valid");
        assert_eq!(config.bind_addr, "0.0.0.0:9090".parse().expect("addr"));
        assert_eq!(config.database_url, "postgres://localhost/db");
        assert_eq!(
            config.allowed_origins,
            vec!["https://app.example", "http://localhost:3000"]
        );
        assert_eq!(config.jwt_ttl_secs, 45 * 60);
        assert_eq!(config.database_pool_size, 4);
        assert_eq!(config.refresh_token_ttl_secs, 7 * 24 * 60 * 60);
        assert!(config.cookie_secure);
        assert_eq!(config.log_level, LogLevel::Debug);
    }

    #[test]
    fn production_requires_explicit_non_loopback_origins_and_secure_cookie() {
        let production = config_from(&[
            ("APP_ENV", "production"),
            ("ALLOWED_ORIGINS", "https://app.example"),
            ("COOKIE_SECURE", "true"),
        ])
        .expect("config production valid");
        assert_eq!(production.app_env, AppEnvironment::Production);
        assert_eq!(production.allowed_origins, vec!["https://app.example"]);
        assert!(production.cookie_secure);

        assert!(matches!(
            config_from(&[("APP_ENV", "production"), ("COOKIE_SECURE", "true")]),
            Err(ConfigError::MissingProductionAllowedOrigins)
        ));
        assert!(matches!(
            config_from(&[
                ("APP_ENV", "production"),
                ("ALLOWED_ORIGINS", "http://localhost:5173"),
                ("COOKIE_SECURE", "true"),
            ]),
            Err(ConfigError::ProductionLoopbackOrigin(_))
        ));
        for loopback in [
            "http://127.0.0.2:5173",
            "http://[::1]:5173",
            "http://LOCALHOST:5173",
        ] {
            assert!(matches!(
                config_from(&[
                    ("APP_ENV", "production"),
                    ("ALLOWED_ORIGINS", loopback),
                    ("COOKIE_SECURE", "true"),
                ]),
                Err(ConfigError::ProductionLoopbackOrigin(_))
            ));
        }
        assert!(matches!(
            config_from(&[
                ("APP_ENV", "production"),
                ("ALLOWED_ORIGINS", "https://app.example"),
                ("COOKIE_SECURE", "false"),
            ]),
            Err(ConfigError::InsecureProductionCookie)
        ));
        assert!(matches!(
            config_from(&[("APP_ENV", "staging")]),
            Err(ConfigError::InvalidAppEnv(_))
        ));
    }

    #[test]
    fn rejects_wildcard_and_invalid_origins() {
        assert!(matches!(
            config_from(&[("ALLOWED_ORIGINS", "*")]),
            Err(ConfigError::InvalidAllowedOrigin(_))
        ));
        assert!(matches!(
            config_from(&[("ALLOWED_ORIGINS", "https://*.example.com")]),
            Err(ConfigError::InvalidAllowedOrigin(_))
        ));
        assert!(matches!(
            config_from(&[("ALLOWED_ORIGINS", "http://localhost:5173/path")]),
            Err(ConfigError::InvalidAllowedOrigin(_))
        ));
        assert!(matches!(
            config_from(&[("ALLOWED_ORIGINS", "ftp://localhost")]),
            Err(ConfigError::InvalidAllowedOrigin(_))
        ));
    }

    #[test]
    fn rejects_invalid_port_and_numbers() {
        assert!(matches!(
            config_from(&[("PORT", "abc")]),
            Err(ConfigError::InvalidPort(_))
        ));
        assert!(matches!(
            config_from(&[("PORT", "70000")]),
            Err(ConfigError::InvalidPort(_))
        ));
        assert!(matches!(
            config_from(&[("DATABASE_POOL_SIZE", "0")]),
            Err(ConfigError::InvalidPositiveInteger {
                name: "DATABASE_POOL_SIZE",
                ..
            })
        ));
    }

    #[test]
    fn rejects_invalid_bind_address() {
        let result = config_from(&[("HOST", "host dengan spasi"), ("PORT", "8080")]);
        assert!(matches!(result, Err(ConfigError::InvalidBindAddress(_))));
    }

    #[test]
    fn rejects_invalid_boolean_and_refresh_ttl() {
        assert!(matches!(
            config_from(&[("COOKIE_SECURE", "mungkin")]),
            Err(ConfigError::InvalidBoolean {
                name: "COOKIE_SECURE",
                ..
            })
        ));
        assert!(matches!(
            config_from(&[("REFRESH_TOKEN_TTL_DAYS", "0")]),
            Err(ConfigError::InvalidPositiveInteger {
                name: "REFRESH_TOKEN_TTL_DAYS",
                ..
            })
        ));
        assert!(matches!(
            config_from(&[("REFRESH_TOKEN_TTL_DAYS", "366")]),
            Err(ConfigError::InvalidPositiveInteger {
                name: "REFRESH_TOKEN_TTL_DAYS",
                ..
            })
        ));
        assert!(matches!(
            config_from(&[("JWT_TTL_MINUTES", "0")]),
            Err(ConfigError::InvalidPositiveInteger {
                name: "JWT_TTL_MINUTES",
                ..
            })
        ));
        assert!(matches!(
            config_from(&[("JWT_TTL_MINUTES", "1441")]),
            Err(ConfigError::InvalidPositiveInteger {
                name: "JWT_TTL_MINUTES",
                ..
            })
        ));
    }

    #[test]
    fn debug_output_redacts_database_password_and_jwt_secret() {
        let config = config_from(&[
            (
                "DATABASE_URL",
                "postgresql://mey:rahasia@db.internal:5432/toko",
            ),
            ("JWT_SECRET", "super-secret-jwt-value-yang-panjang-sekali"),
        ])
        .expect("config valid");
        let debug = format!("{config:?}");
        assert!(!debug.contains("rahasia"), "password bocor: {debug}");
        assert!(
            !debug.contains("super-secret-jwt-value"),
            "secret bocor: {debug}"
        );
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
