//! Error envelope API sesuai `docs/api.md`.

use std::collections::BTreeMap;
use std::fmt;

use serde_json::{Map, Value, json};

use crate::api::http::Response;

pub const DEFAULT_VALIDATION_MESSAGE: &str = "Data yang dikirim belum valid.";

#[derive(Debug)]
pub struct ApiError {
    status: u16,
    code: &'static str,
    message: String,
    fields: Option<BTreeMap<String, String>>,
    log_detail: Option<String>,
}

impl ApiError {
    fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            fields: None,
            log_detail: None,
        }
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(400, "VALIDATION_ERROR", message)
    }

    pub fn validation_field(field: &str, message: impl Into<String>) -> Self {
        let mut error = Self::new(400, "VALIDATION_ERROR", DEFAULT_VALIDATION_MESSAGE);
        let mut fields = BTreeMap::new();
        fields.insert(field.to_owned(), message.into());
        error.fields = Some(fields);
        error
    }

    pub fn unauthenticated(message: impl Into<String>) -> Self {
        Self::new(401, "UNAUTHENTICATED", message)
    }

    pub fn invalid_credentials() -> Self {
        Self::new(
            401,
            "INVALID_CREDENTIALS",
            "Email/username atau kata sandi salah.",
        )
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(403, "FORBIDDEN", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(404, "NOT_FOUND", message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(409, "CONFLICT", message)
    }

    pub fn invalid_transition(message: impl Into<String>) -> Self {
        Self::new(409, "INVALID_TRANSITION", message)
    }

    pub fn insufficient_stock(message: impl Into<String>) -> Self {
        Self::new(409, "INSUFFICIENT_STOCK", message)
    }

    pub fn payload_too_large() -> Self {
        Self::new(413, "PAYLOAD_TOO_LARGE", "Ukuran body melebihi 1 MB.")
    }

    pub fn unsupported_media_type() -> Self {
        Self::new(
            415,
            "UNSUPPORTED_MEDIA_TYPE",
            "Content-Type harus application/json.",
        )
    }

    pub fn internal(detail: impl Into<String>) -> Self {
        Self {
            status: 500,
            code: "INTERNAL_ERROR",
            message: "Terjadi kesalahan pada server.".to_owned(),
            fields: None,
            log_detail: Some(detail.into()),
        }
    }

    pub fn db(err: postgres::Error) -> Self {
        Self::internal(format!("database error: {err}"))
    }

    pub fn status(&self) -> u16 {
        self.status
    }

    pub fn to_response(&self) -> Response {
        if let Some(detail) = &self.log_detail {
            eprintln!("[error] {detail}");
        }
        let mut error = Map::new();
        error.insert("code".to_owned(), Value::String(self.code.to_owned()));
        error.insert("message".to_owned(), Value::String(self.message.clone()));
        if let Some(fields) = &self.fields {
            let map: Map<String, Value> = fields
                .iter()
                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                .collect();
            error.insert("fields".to_owned(), Value::Object(map));
        }
        Response::json(self.status, json!({ "error": Value::Object(error) }))
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.status, self.code, self.message)
    }
}

impl std::error::Error for ApiError {}

/// `true` bila error PostgreSQL adalah pelanggaran constraint UNIQUE.
pub fn is_unique_violation(err: &postgres::Error) -> bool {
    matches!(
        err.code(),
        Some(code) if *code == postgres::error::SqlState::UNIQUE_VIOLATION
    )
}
