//! Error domain yang dipetakan terpusat ke error envelope API.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    Validation {
        field: Option<String>,
        message: String,
    },
    Unauthenticated(String),
    InvalidCredentials,
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    InvalidTransition(String),
    InsufficientStock(String),
    Internal(String),
}

impl DomainError {
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation {
            field: None,
            message: message.into(),
        }
    }

    pub fn validation_field(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Validation {
            field: Some(field.into()),
            message: message.into(),
        }
    }

    pub fn unauthenticated(message: impl Into<String>) -> Self {
        Self::Unauthenticated(message.into())
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::Forbidden(message.into())
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::Conflict(message.into())
    }

    pub fn invalid_transition(message: impl Into<String>) -> Self {
        Self::InvalidTransition(message.into())
    }

    pub fn insufficient_stock(message: impl Into<String>) -> Self {
        Self::InsufficientStock(message.into())
    }

    pub fn internal(detail: impl Into<String>) -> Self {
        Self::Internal(detail.into())
    }
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation { message, .. }
            | Self::Unauthenticated(message)
            | Self::Forbidden(message)
            | Self::NotFound(message)
            | Self::Conflict(message)
            | Self::InvalidTransition(message)
            | Self::InsufficientStock(message)
            | Self::Internal(message) => f.write_str(message),
            Self::InvalidCredentials => f.write_str("Email/username atau kata sandi salah."),
        }
    }
}

impl std::error::Error for DomainError {}

impl From<postgres::Error> for DomainError {
    fn from(err: postgres::Error) -> Self {
        Self::internal(format!("database error: {err}"))
    }
}

impl From<crate::db::DbError> for DomainError {
    fn from(err: crate::db::DbError) -> Self {
        Self::internal(err.to_string())
    }
}
