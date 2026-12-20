//! Fondasi router Axum untuk migrasi bertahap dari server HTTP sinkron.
//!
//! AXUM-01 hanya menyiapkan inisialisasi router; rute mulai dipindahkan
//! (dimulai dari health) pada tiket berikutnya.

use axum::Router;
use axum::middleware;
use axum::routing::get;

use crate::api::AppState;
use crate::api::handlers::health;
use crate::api::routes::{self, cors};

/// Bangun router Axum dengan state aplikasi yang di-inject lewat `.with_state`.
///
/// Endpoint lain dimigrasikan bertahap dari server sinkron legacy.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .nest("/api/v1", routes::api_v1_routes())
        .layer(middleware::from_fn_with_state(state.clone(), cors::cors))
        .with_state(state)
}
