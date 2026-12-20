//! Error envelope API sesuai `docs/api.md` dan pemetaan terpusat dari DomainError.

use std::collections::BTreeMap;
use std::fmt;

use axum::Json;
use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response as AxumResponse};
use serde_json::{Map, Value, json};

use crate::api::http::Response;
use crate::domain::DomainError;
use crate::logging;

pub const DEFAULT_VALIDATION_MESSAGE: &str = "Data yang dikirim belum valid.";

#[derive(Debug)]
pub struct ApiError {
    status: u16,
    code: &'static str,
    message: String,
    fields: Option<BTreeMap<String, String>>,
    log_detail: Option<Box<str>>,
    headers: Vec<(String, String)>,
}

impl ApiError {
    fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            fields: None,
            log_detail: None,
            headers: Vec::new(),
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

    pub fn method_not_allowed(allowed: &str) -> Self {
        let mut error = Self::new(
            405,
            "METHOD_NOT_ALLOWED",
            "Method tidak diizinkan untuk endpoint ini.",
        );
        error.headers.push(("Allow".to_owned(), allowed.to_owned()));
        error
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

    pub fn rate_limited(retry_after_secs: u64) -> Self {
        let mut error = Self::new(
            429,
            "RATE_LIMITED",
            "Terlalu banyak percobaan. Coba lagi beberapa saat lagi.",
        );
        error.headers.push((
            "Retry-After".to_owned(),
            retry_after_secs.max(1).to_string(),
        ));
        error
    }

    pub fn internal(detail: impl Into<String>) -> Self {
        Self {
            status: 500,
            code: "INTERNAL_ERROR",
            message: "Terjadi kesalahan pada server.".to_owned(),
            fields: None,
            log_detail: Some(detail.into().into_boxed_str()),
            headers: Vec::new(),
        }
    }

    pub fn service_unavailable(message: impl Into<String>) -> Self {
        Self::new(503, "SERVICE_UNAVAILABLE", message)
    }

    pub fn status(&self) -> u16 {
        self.status
    }

    pub fn to_response(&self) -> Response {
        if let Some(detail) = &self.log_detail {
            logging::error("api", detail);
        }
        let mut response = Response::json(self.status, self.error_value());
        for (name, value) in &self.headers {
            response = response.with_header(name, value);
        }
        response
    }

    fn error_value(&self) -> Value {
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
        json!({ "error": Value::Object(error) })
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> AxumResponse {
        if let Some(detail) = &self.log_detail {
            logging::error("api", detail);
        }
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let mut response = (status, Json(self.error_value())).into_response();
        for (name, value) in &self.headers {
            let (Ok(name), Ok(value)) = (
                HeaderName::from_bytes(name.as_bytes()),
                HeaderValue::from_str(value),
            ) else {
                continue;
            };
            response.headers_mut().insert(name, value);
        }
        response
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.status, self.code, self.message)
    }
}

impl std::error::Error for ApiError {}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::Validation {
                field: Some(field),
                message,
            } => Self::validation_field(&field, message),
            DomainError::Validation {
                field: None,
                message,
            } => Self::validation(message),
            DomainError::Unauthenticated(message) => Self::unauthenticated(message),
            DomainError::InvalidCredentials => Self::invalid_credentials(),
            DomainError::Forbidden(message) => Self::forbidden(message),
            DomainError::NotFound(message) => Self::not_found(message),
            DomainError::Conflict(message) => Self::conflict(message),
            DomainError::InvalidTransition(message) => Self::invalid_transition(message),
            DomainError::InsufficientStock(message) => Self::insufficient_stock(message),
            DomainError::Internal(detail) => Self::internal(detail),
        }
    }
}

/// `true` bila error PostgreSQL adalah pelanggaran constraint UNIQUE.
pub fn is_unique_violation(err: &postgres::Error) -> bool {
    crate::domain::repository::is_unique_violation(err)
}
