//! Helper ekstraksi kolom PostgreSQL dan format waktu ISO 8601 UTC.

use postgres::Row;

use crate::api::error::ApiError;

pub fn row_string(row: &Row, column: &str) -> Result<String, ApiError> {
    row.try_get::<_, String>(column)
        .map_err(|err| ApiError::internal(format!("kolom {column}: {err}")))
}

pub fn row_opt_string(row: &Row, column: &str) -> Result<Option<String>, ApiError> {
    row.try_get::<_, Option<String>>(column)
        .map_err(|err| ApiError::internal(format!("kolom {column}: {err}")))
}

pub fn row_i64(row: &Row, column: &str) -> Result<i64, ApiError> {
    row.try_get::<_, i64>(column)
        .map_err(|err| ApiError::internal(format!("kolom {column}: {err}")))
}

pub fn row_i32(row: &Row, column: &str) -> Result<i32, ApiError> {
    row.try_get::<_, i32>(column)
        .map_err(|err| ApiError::internal(format!("kolom {column}: {err}")))
}

pub fn row_bool(row: &Row, column: &str) -> Result<bool, ApiError> {
    row.try_get::<_, bool>(column)
        .map_err(|err| ApiError::internal(format!("kolom {column}: {err}")))
}

pub fn row_opt_bool(row: &Row, column: &str) -> Result<Option<bool>, ApiError> {
    row.try_get::<_, Option<bool>>(column)
        .map_err(|err| ApiError::internal(format!("kolom {column}: {err}")))
}
