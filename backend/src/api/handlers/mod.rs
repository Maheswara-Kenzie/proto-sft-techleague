//! Handler API v1 tipis: parsing input, autentikasi, pemanggilan service domain.

pub mod auth;
pub mod catalog;
pub mod dashboard;
pub mod health;
pub mod inventory;
pub mod orders;
pub mod products;
pub mod qc;

use crate::api::AppState;
use crate::api::error::ApiError;
use crate::api::http::Request;
use crate::api::validate::validate_uuid;
use crate::auth::AuthContext;
use crate::db::PooledClient;

/// Validasi `Authorization: Bearer <jwt>` lalu pastikan sesi masih aktif di database.
pub fn require_auth(
    state: &AppState,
    request: &Request,
) -> Result<(PooledClient, AuthContext), ApiError> {
    let header = request
        .header("authorization")
        .ok_or_else(|| ApiError::unauthenticated("Token sesi diperlukan."))?;
    let mut parts = header.splitn(2, ' ');
    let (Some(scheme), Some(token)) = (parts.next(), parts.next()) else {
        return Err(ApiError::unauthenticated("Token sesi tidak valid."));
    };
    let token = token.trim();
    if !scheme.eq_ignore_ascii_case("bearer") || token.is_empty() {
        return Err(ApiError::unauthenticated("Token sesi tidak valid."));
    }

    // Verifikasi signature/expiry JWT sebelum menyentuh database.
    let claims = state
        .jwt()
        .verify(token)
        .map_err(|_| ApiError::unauthenticated("Token tidak valid atau sudah berakhir."))?;

    let mut pooled = state.acquire()?;
    let client = pooled
        .client_mut()
        .map_err(|err| ApiError::internal(format!("pool: {err}")))?;
    let context = crate::auth::service::session_for_claims(client, token, &claims)?;
    Ok((pooled, context))
}

pub fn path_uuid(raw: &str, field: &str) -> Result<String, ApiError> {
    validate_uuid(raw, field)
}
