//! Endpoint autentikasi: register, login, logout, me.

use postgres::Client;
use serde_json::{Value, json};

use crate::api::AppState;
use crate::api::error::ApiError;
use crate::api::http::{Request, Response};
use crate::api::validate::{required_string, required_trimmed_text, validate_email};
use crate::auth::{self, AuthContext};

pub fn register(state: &AppState, request: &Request) -> Result<Response, ApiError> {
    state.check_auth_rate_limit("register", request)?;
    let object = request.json_object()?;
    let full_name = required_trimmed_text(&object, "fullName", "Nama lengkap", 1, 120)?;
    let store_name = required_trimmed_text(&object, "storeName", "Nama toko", 1, 120)?;
    let category_code = match object.get("storeCategoryCode") {
        Some(Value::String(value)) if !value.trim().is_empty() => value.trim().to_owned(),
        Some(_) | None => {
            return Err(ApiError::validation_field(
                "storeCategoryCode",
                "Kategori toko wajib diisi.",
            ));
        }
    };
    let email = validate_email(&required_string(&object, "email", "Email")?)?;
    let password = required_string(&object, "password", "Kata sandi")?;
    let password_len = password.chars().count();
    if !(8..=128).contains(&password_len) {
        return Err(ApiError::validation_field(
            "password",
            "Kata sandi harus 8–128 karakter.",
        ));
    }

    let mut pooled = state.acquire()?;
    let client = pooled
        .client_mut()
        .map_err(|err| ApiError::internal(format!("pool: {err}")))?;
    let result = auth::service::register(
        client,
        state.jwt(),
        auth::service::RegisterInput {
            full_name,
            store_name,
            category_code,
            email,
            password,
        },
    )?;

    Ok(Response::json(
        201,
        session_json(
            &result.token,
            &result.expires_at,
            &result.context,
        ),
    ))
}

pub fn login(state: &AppState, request: &Request) -> Result<Response, ApiError> {
    state.check_auth_rate_limit("login", request)?;
    let object = request.json_object()?;
    let identifier_raw = required_string(&object, "identifier", "Email/username")?;
    let identifier = identifier_raw.trim();
    if identifier.is_empty() {
        return Err(ApiError::validation_field(
            "identifier",
            "Email/username wajib diisi.",
        ));
    }
    let password = required_string(&object, "password", "Kata sandi")?;
    if password.is_empty() {
        return Err(ApiError::validation_field(
            "password",
            "Kata sandi wajib diisi.",
        ));
    }

    let mut pooled = state.acquire()?;
    let client = pooled
        .client_mut()
        .map_err(|err| ApiError::internal(format!("pool: {err}")))?;
    let result = auth::service::login(
        client,
        state.jwt(),
        auth::service::LoginInput {
            identifier: identifier.to_owned(),
            password,
        },
    )?;

    Ok(Response::json(
        200,
        session_json(
            &result.token,
            &result.expires_at,
            &result.context,
        ),
    ))
}

pub fn logout(client: &mut Client, auth: &AuthContext) -> Result<Response, ApiError> {
    auth::service::logout(client, auth)?;
    Ok(Response::empty(204))
}

pub fn me(auth: &AuthContext) -> Response {
    Response::json(
        200,
        json!({
            "user": auth.user_json(),
            "store": auth.store_json(),
        }),
    )
}

fn session_json(token: &str, expires_at: &str, context: &AuthContext) -> Value {
    json!({
        "token": token,
        "expiresAt": expires_at,
        "user": context.user_json(),
        "store": context.store_json(),
    })
}
