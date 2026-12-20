//! Logging minimal std-only dengan level dan redaksi detail sensitif.

use std::fmt;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum LogLevel {
    Error = 1,
    Warn = 2,
    Info = 3,
    Debug = 4,
}

impl LogLevel {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "error" => Some(Self::Error),
            "warn" | "warning" => Some(Self::Warn),
            "info" => Some(Self::Info),
            "debug" => Some(Self::Debug),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

static CURRENT_LEVEL: AtomicU8 = AtomicU8::new(LogLevel::Info as u8);

pub fn init(level: LogLevel) {
    CURRENT_LEVEL.store(level as u8, Ordering::Relaxed);
}

pub fn enabled(level: LogLevel) -> bool {
    (level as u8) <= CURRENT_LEVEL.load(Ordering::Relaxed)
}

pub fn log(level: LogLevel, component: &str, message: &str) {
    if !enabled(level) {
        return;
    }
    eprintln!(
        "[{}] [{}] {}",
        level.as_str(),
        component,
        sanitize_log_detail(message)
    );
}

pub fn error(component: &str, message: &str) {
    log(LogLevel::Error, component, message);
}

pub fn warn(component: &str, message: &str) {
    log(LogLevel::Warn, component, message);
}

pub fn info(component: &str, message: &str) {
    log(LogLevel::Info, component, message);
}

pub fn debug(component: &str, message: &str) {
    log(LogLevel::Debug, component, message);
}

/// Bersihkan detail log: hapus baris baru, redaksi email/secret sederhana, batasi panjang.
pub fn sanitize_log_detail(detail: &str) -> String {
    let flattened: String = detail
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let mut redacted = Vec::new();
    for word in flattened.split_whitespace() {
        let lower = word.to_ascii_lowercase();
        if lower.starts_with("password=")
            || lower.starts_with("token=")
            || lower.starts_with("secret=")
            || lower.starts_with("authorization=")
        {
            redacted.push("<disamarkan>");
        } else if looks_like_email(word) {
            redacted.push("<email-disamarkan>");
        } else {
            redacted.push(word);
        }
    }
    let joined = redacted.join(" ");
    if joined.chars().count() > 300 {
        let prefix: String = joined.chars().take(300).collect();
        format!("{prefix}…")
    } else {
        joined
    }
}

fn looks_like_email(word: &str) -> bool {
    let trimmed = word.trim_matches(|ch: char| matches!(ch, ',' | ';' | ':' | '(' | ')' | '"'));
    let Some((local, domain)) = trimmed.split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.contains('@')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_levels() {
        assert_eq!(LogLevel::parse("error"), Some(LogLevel::Error));
        assert_eq!(LogLevel::parse("WARN"), Some(LogLevel::Warn));
        assert_eq!(LogLevel::parse("info"), Some(LogLevel::Info));
        assert_eq!(LogLevel::parse("debug"), Some(LogLevel::Debug));
        assert_eq!(LogLevel::parse("trace"), None);
    }

    #[test]
    fn sanitizes_sensitive_details_and_truncates() {
        let clean = sanitize_log_detail(
            "login gagal password=rahasia untuk mey@toko.id\nSELECT * FROM users",
        );
        assert!(!clean.contains("rahasia"));
        assert!(!clean.contains("mey@toko.id"));
        assert!(clean.contains("<disamarkan>"));
        assert!(clean.contains("<email-disamarkan>"));
        assert!(!clean.contains('\n'));

        let long = "x".repeat(400);
        assert!(sanitize_log_detail(&long).chars().count() <= 301);
    }
}
