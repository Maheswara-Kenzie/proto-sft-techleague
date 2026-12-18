//! Helper pemetaan baris PostgreSQL untuk lapisan domain (tanpa ketergantungan HTTP).

use postgres::Row;

use crate::domain::DomainError;

pub fn row_string(row: &Row, column: &str) -> Result<String, DomainError> {
    row.try_get::<_, String>(column)
        .map_err(|err| DomainError::internal(format!("kolom {column}: {err}")))
}

pub fn row_opt_string(row: &Row, column: &str) -> Result<Option<String>, DomainError> {
    row.try_get::<_, Option<String>>(column)
        .map_err(|err| DomainError::internal(format!("kolom {column}: {err}")))
}

pub fn row_i64(row: &Row, column: &str) -> Result<i64, DomainError> {
    row.try_get::<_, i64>(column)
        .map_err(|err| DomainError::internal(format!("kolom {column}: {err}")))
}

pub fn row_i32(row: &Row, column: &str) -> Result<i32, DomainError> {
    row.try_get::<_, i32>(column)
        .map_err(|err| DomainError::internal(format!("kolom {column}: {err}")))
}

pub fn row_bool(row: &Row, column: &str) -> Result<bool, DomainError> {
    row.try_get::<_, bool>(column)
        .map_err(|err| DomainError::internal(format!("kolom {column}: {err}")))
}

pub fn row_opt_bool(row: &Row, column: &str) -> Result<Option<bool>, DomainError> {
    row.try_get::<_, Option<bool>>(column)
        .map_err(|err| DomainError::internal(format!("kolom {column}: {err}")))
}

pub fn is_unique_violation(err: &postgres::Error) -> bool {
    matches!(
        err.code(),
        Some(code) if *code == postgres::error::SqlState::UNIQUE_VIOLATION
    )
}

pub fn is_check_or_foreign_violation(err: &postgres::Error) -> bool {
    matches!(
        err.code(),
        Some(code)
            if *code == postgres::error::SqlState::CHECK_VIOLATION
                || *code == postgres::error::SqlState::FOREIGN_KEY_VIOLATION
    )
}
