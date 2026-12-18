//! Endpoint publik: health check dan daftar kategori toko.

use serde_json::json;

use crate::api::AppState;
use crate::api::error::ApiError;
use crate::api::http::{Request, Response};
use crate::api::util::row_string;

pub fn health(state: &AppState) -> Response {
    let healthy = match state.connect() {
        Ok(mut client) => match client.simple_query("SELECT 1") {
            Ok(_) => true,
            Err(err) => {
                eprintln!("[health] database tidak siap: {err}");
                false
            }
        },
        Err(err) => {
            eprintln!("[health] koneksi database gagal: {err}");
            false
        }
    };

    if healthy {
        Response::json(200, json!({ "status": "ok" }))
    } else {
        Response::json(503, json!({ "status": "degraded" }))
    }
}

pub fn store_categories(state: &AppState, _request: &Request) -> Result<Response, ApiError> {
    let mut client = state.connect()?;
    let rows = client
        .query(
            "SELECT code, name FROM store_categories ORDER BY sort_order",
            &[],
        )
        .map_err(ApiError::db)?;
    let mut data = Vec::with_capacity(rows.len());
    for row in rows {
        data.push(json!({
            "code": row_string(&row, "code")?,
            "name": row_string(&row, "name")?,
        }));
    }
    Ok(Response::json(200, json!({ "data": data })))
}
