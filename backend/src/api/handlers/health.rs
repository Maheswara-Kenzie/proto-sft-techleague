//! Handler health check Axum: publik, tanpa autentikasi, tanpa operasi database.

use axum::Json;
use serde_json::{Value, json};

/// `GET /health` — status proses; startup sudah memverifikasi kesiapan database.
pub async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}
