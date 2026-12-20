//! Endpoint publik: health check dan daftar kategori toko.

use postgres::Client;
use serde_json::json;

use crate::api::AppState;
use crate::api::error::ApiError;
use crate::api::http::Response;
use crate::domain::repository::row_string;
use crate::logging;

pub fn health(state: &AppState) -> Response {
    let healthy = match state.acquire() {
        Ok(mut pooled) => match pooled.client_mut() {
            Ok(client) => match client.simple_query("SELECT 1") {
                Ok(_) => true,
                Err(err) => {
                    logging::warn("health", &format!("database tidak siap: {err}"));
                    false
                }
            },
            Err(err) => {
                logging::warn("health", &format!("koneksi pool tidak tersedia: {err}"));
                false
            }
        },
        Err(err) => {
            logging::warn("health", &format!("database tidak dapat diakses: {err}"));
            false
        }
    };

    if healthy {
        Response::json(200, json!({ "status": "ok" }))
    } else {
        Response::json(503, json!({ "status": "degraded" }))
    }
}

pub fn store_categories(client: &mut Client) -> Result<Response, ApiError> {
    let rows = client
        .query(
            "SELECT code, name FROM store_categories ORDER BY sort_order",
            &[],
        )
        .map_err(|err| ApiError::internal(format!("query kategori: {err}")))?;
    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(json!({
            "code": row_string(row, "code")?,
            "name": row_string(row, "name")?,
        }));
    }
    Ok(Response::json(200, json!({ "data": data })))
}
