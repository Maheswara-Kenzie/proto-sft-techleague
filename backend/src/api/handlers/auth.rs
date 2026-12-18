//! Endpoint autentikasi: register, login, logout, me.

use postgres::Client;
use serde_json::{Value, json};

use crate::api::AppState;
use crate::api::error::{ApiError, is_unique_violation};
use crate::api::handlers::{AuthContext, store_json, user_json};
use crate::api::http::{Request, Response};
use crate::api::util::{row_opt_string, row_string};
use crate::api::validate::{required_string, required_trimmed_text, validate_email};
use crate::auth::{generate_session_token, hash_password, hash_session_token, verify_password};

pub fn register(state: &AppState, request: &Request) -> Result<Response, ApiError> {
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

    let password_hash = hash_password(&password)
        .map_err(|err| ApiError::internal(format!("hash password gagal: {err}")))?;
    let token = generate_session_token()
        .map_err(|err| ApiError::internal(format!("generate token gagal: {err}")))?;
    let token_hash = hash_session_token(&token);

    let mut client = state.connect()?;
    let mut tx = client.transaction().map_err(ApiError::db)?;

    let category = tx
        .query_opt(
            "SELECT id, code, name FROM store_categories WHERE code = $1",
            &[&category_code],
        )
        .map_err(ApiError::db)?;
    let Some(category) = category else {
        return Err(ApiError::validation_field(
            "storeCategoryCode",
            "Kategori toko tidak valid.",
        ));
    };
    let category_id: i16 = category
        .try_get("id")
        .map_err(|err| ApiError::internal(format!("kolom id kategori: {err}")))?;
    let category_code = row_string(&category, "code")?;
    let category_name = row_string(&category, "name")?;

    let store_row = tx
        .query_one(
            "INSERT INTO stores (name, category_id) VALUES ($1, $2) RETURNING id::text AS id",
            &[&store_name, &category_id],
        )
        .map_err(ApiError::db)?;
    let store_id = row_string(&store_row, "id")?;

    let user_row = match tx.query_one(
        "INSERT INTO users (store_id, full_name, email, password_hash, role)
         VALUES ($1::text::uuid, $2, $3, $4, 'owner')
         RETURNING id::text AS id",
        &[&store_id, &full_name, &email, &password_hash],
    ) {
        Ok(row) => row,
        Err(err) if is_unique_violation(&err) => {
            return Err(ApiError::conflict("Email sudah terdaftar."));
        }
        Err(err) => return Err(ApiError::db(err)),
    };
    let user_id = row_string(&user_row, "id")?;

    let session_row = tx
        .query_one(
            "INSERT INTO user_sessions (user_id, token_hash, expires_at)
             VALUES ($1::text::uuid, $2, now() + interval '30 days')
             RETURNING to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at",
            &[&user_id, &token_hash],
        )
        .map_err(ApiError::db)?;
    let expires_at = row_string(&session_row, "expires_at")?;

    tx.commit().map_err(ApiError::db)?;

    Ok(Response::json(
        201,
        json!({
            "token": token,
            "expiresAt": expires_at,
            "user": user_json(&user_id, &full_name, &email, None, "owner"),
            "store": store_json(&store_id, &store_name, &category_code, &category_name),
        }),
    ))
}

pub fn login(state: &AppState, request: &Request) -> Result<Response, ApiError> {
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

    let mut client = state.connect()?;
    let row = client
        .query_opt(
            "SELECT u.id::text AS user_id, u.full_name, u.email, u.username,
                    u.password_hash, u.role,
                    st.id::text AS store_id, st.name AS store_name,
                    c.code AS category_code, c.name AS category_name
             FROM users u
             JOIN stores st ON st.id = u.store_id
             JOIN store_categories c ON c.id = st.category_id
             WHERE lower(u.email) = lower($1) OR u.username = $1
             LIMIT 1",
            &[&identifier],
        )
        .map_err(ApiError::db)?;
    let Some(row) = row else {
        return Err(ApiError::invalid_credentials());
    };

    let password_hash = row_string(&row, "password_hash")?;
    let matches = verify_password(&password, &password_hash)
        .map_err(|err| ApiError::internal(format!("verifikasi password gagal: {err}")))?;
    if !matches {
        return Err(ApiError::invalid_credentials());
    }

    let user_id = row_string(&row, "user_id")?;
    let full_name = row_string(&row, "full_name")?;
    let email = row_string(&row, "email")?;
    let username = row_opt_string(&row, "username")?;
    let role = row_string(&row, "role")?;
    let store_id = row_string(&row, "store_id")?;
    let store_name = row_string(&row, "store_name")?;
    let category_code = row_string(&row, "category_code")?;
    let category_name = row_string(&row, "category_name")?;

    let token = generate_session_token()
        .map_err(|err| ApiError::internal(format!("generate token gagal: {err}")))?;
    let token_hash = hash_session_token(&token);
    let session_row = client
        .query_one(
            "INSERT INTO user_sessions (user_id, token_hash, expires_at)
             VALUES ($1::text::uuid, $2, now() + interval '30 days')
             RETURNING to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at",
            &[&user_id, &token_hash],
        )
        .map_err(ApiError::db)?;
    let expires_at = row_string(&session_row, "expires_at")?;

    Ok(Response::json(
        200,
        json!({
            "token": token,
            "expiresAt": expires_at,
            "user": user_json(&user_id, &full_name, &email, username.as_deref(), &role),
            "store": store_json(&store_id, &store_name, &category_code, &category_name),
        }),
    ))
}

pub fn logout(client: &mut Client, auth: &AuthContext) -> Result<Response, ApiError> {
    client
        .execute(
            "UPDATE user_sessions SET revoked_at = now()
             WHERE id = $1::text::uuid AND revoked_at IS NULL",
            &[&auth.session_id],
        )
        .map_err(ApiError::db)?;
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
