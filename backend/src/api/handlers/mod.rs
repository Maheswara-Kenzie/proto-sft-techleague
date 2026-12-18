//! Handler API v1 dan helper autentikasi token opaque.

pub mod auth;
pub mod catalog;
pub mod dashboard;
pub mod inventory;
pub mod orders;
pub mod products;
pub mod qc;

use postgres::Client;
use serde_json::json;

use crate::api::AppState;
use crate::api::error::ApiError;
use crate::api::http::Request;
use crate::api::util::{row_opt_string, row_string};
use crate::api::validate::validate_uuid;
use crate::auth::hash_session_token;

/// Konteks sesi terautentikasi (sudah divalidasi terhadap `user_sessions`).
pub struct AuthContext {
    pub session_id: String,
    pub user_id: String,
    pub store_id: String,
    pub full_name: String,
    pub email: String,
    pub username: Option<String>,
    pub role: String,
    pub store_name: String,
    pub category_code: String,
    pub category_name: String,
}

impl AuthContext {
    pub fn user_json(&self) -> serde_json::Value {
        user_json(
            &self.user_id,
            &self.full_name,
            &self.email,
            self.username.as_deref(),
            &self.role,
        )
    }

    pub fn store_json(&self) -> serde_json::Value {
        store_json(
            &self.store_id,
            &self.store_name,
            &self.category_code,
            &self.category_name,
        )
    }
}

pub fn user_json(
    id: &str,
    full_name: &str,
    email: &str,
    username: Option<&str>,
    role: &str,
) -> serde_json::Value {
    json!({
        "id": id,
        "fullName": full_name,
        "email": email,
        "username": username,
        "role": role,
    })
}

pub fn store_json(
    id: &str,
    name: &str,
    category_code: &str,
    category_name: &str,
) -> serde_json::Value {
    json!({
        "id": id,
        "name": name,
        "categoryCode": category_code,
        "categoryName": category_name,
    })
}

/// Validasi `Authorization: Bearer <token>` dan muat konteks user + toko.
pub fn require_auth(
    state: &AppState,
    request: &Request,
) -> Result<(Client, AuthContext), ApiError> {
    let header = request
        .header("authorization")
        .ok_or_else(|| ApiError::unauthenticated("Token sesi diperlukan."))?;
    let mut parts = header.splitn(2, ' ');
    let (Some(scheme), Some(token)) = (parts.next(), parts.next()) else {
        return Err(ApiError::unauthenticated("Token sesi tidak valid."));
    };
    if !scheme.eq_ignore_ascii_case("bearer") || token.trim().is_empty() {
        return Err(ApiError::unauthenticated("Token sesi tidak valid."));
    }
    let token_hash = hash_session_token(token.trim());

    let mut client = state.connect()?;
    let row = client
        .query_opt(
            "SELECT s.id::text AS session_id,
                    u.id::text AS user_id,
                    u.full_name, u.email, u.username, u.role,
                    st.id::text AS store_id, st.name AS store_name,
                    c.code AS category_code, c.name AS category_name
             FROM user_sessions s
             JOIN users u ON u.id = s.user_id
             JOIN stores st ON st.id = u.store_id
             JOIN store_categories c ON c.id = st.category_id
             WHERE s.token_hash = $1
               AND s.revoked_at IS NULL
               AND s.expires_at > now()",
            &[&token_hash],
        )
        .map_err(ApiError::db)?;
    let Some(row) = row else {
        return Err(ApiError::unauthenticated(
            "Sesi tidak valid atau sudah berakhir.",
        ));
    };

    Ok((
        client,
        AuthContext {
            session_id: row_string(&row, "session_id")?,
            user_id: row_string(&row, "user_id")?,
            store_id: row_string(&row, "store_id")?,
            full_name: row_string(&row, "full_name")?,
            email: row_string(&row, "email")?,
            username: row_opt_string(&row, "username")?,
            role: row_string(&row, "role")?,
            store_name: row_string(&row, "store_name")?,
            category_code: row_string(&row, "category_code")?,
            category_name: row_string(&row, "category_name")?,
        },
    ))
}

pub fn path_uuid(raw: &str, field: &str) -> Result<String, ApiError> {
    validate_uuid(raw, field)
}
