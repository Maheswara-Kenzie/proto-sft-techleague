//! Use-case autentikasi: register, login, logout, verifikasi token, cleanup sesi.

use postgres::Client;

use crate::auth::AuthContext;
use crate::auth::password::{dummy_verify_password, hash_password, verify_password};
use crate::auth::store::{self, LoginUser};
use crate::auth::token::{JwtService, hash_session_token};
use crate::domain::DomainError;

pub struct RegisterInput {
    pub full_name: String,
    pub store_name: String,
    pub category_code: String,
    pub email: String,
    pub password: String,
}

pub struct LoginInput {
    pub identifier: String,
    pub password: String,
}

/// Hasil autentikasi sukses; token hanya dikembalikan sekali ke pemanggil.
pub struct AuthenticatedUser {
    pub token: String,
    pub expires_at: String,
    pub context: AuthContext,
}

fn ensure_unique_violation(err: &postgres::Error) -> bool {
    matches!(
        err.code(),
        Some(code) if *code == postgres::error::SqlState::UNIQUE_VIOLATION
    )
}

fn internal(err: impl std::fmt::Display) -> DomainError {
    DomainError::internal(err.to_string())
}

fn context_from_login(user: LoginUser, session_id: String) -> AuthContext {
    AuthContext {
        session_id,
        user_id: user.id,
        store_id: user.store_id,
        full_name: user.full_name,
        email: user.email,
        username: user.username,
        role: user.role,
        store_name: user.store_name,
        category_code: user.category_code,
        category_name: user.category_name,
    }
}

pub fn register(
    client: &mut Client,
    jwt: &JwtService,
    input: RegisterInput,
) -> Result<AuthenticatedUser, DomainError> {
    let password_hash = hash_password(&input.password).map_err(internal)?;

    let mut tx = client.transaction().map_err(internal)?;
    let Some(category) =
        store::find_category_by_code(&mut tx, &input.category_code).map_err(internal)?
    else {
        return Err(DomainError::validation_field(
            "storeCategoryCode",
            "Kategori toko tidak valid.",
        ));
    };
    let store_id =
        store::insert_store(&mut tx, &input.store_name, category.id).map_err(internal)?;
    let user_id = match store::insert_user(
        &mut tx,
        &store_id,
        &input.full_name,
        &input.email,
        &password_hash,
    ) {
        Ok(id) => id,
        Err(err) if ensure_unique_violation(&err) => {
            return Err(DomainError::conflict("Email sudah terdaftar."));
        }
        Err(err) => return Err(internal(err)),
    };

    let issued = jwt
        .issue(&user_id, &store_id)
        .map_err(|err| internal(format!("gagal membuat token: {err}")))?;
    let token_hash = hash_session_token(&issued.token);
    let (session_id, expires_at) =
        store::insert_session(&mut tx, &user_id, &token_hash, issued.expires_at)
            .map_err(internal)?;
    tx.commit().map_err(internal)?;

    let context = AuthContext {
        session_id,
        user_id,
        store_id,
        full_name: input.full_name,
        email: input.email,
        username: None,
        role: "owner".to_owned(),
        store_name: input.store_name,
        category_code: category.code,
        category_name: category.name,
    };
    Ok(AuthenticatedUser {
        token: issued.token,
        expires_at,
        context,
    })
}

pub fn login(
    client: &mut Client,
    jwt: &JwtService,
    input: LoginInput,
) -> Result<AuthenticatedUser, DomainError> {
    let Some(user) = store::find_login_user(client, &input.identifier).map_err(internal)? else {
        dummy_verify_password(&input.password);
        return Err(DomainError::InvalidCredentials);
    };
    let matches = verify_password(&input.password, &user.password_hash)
        .map_err(|err| internal(format!("verifikasi password gagal: {err}")))?;
    if !matches {
        return Err(DomainError::InvalidCredentials);
    }

    let issued = jwt
        .issue(&user.id, &user.store_id)
        .map_err(|err| internal(format!("gagal membuat token: {err}")))?;
    let token_hash = hash_session_token(&issued.token);
    let (session_id, expires_at) =
        store::insert_session(client, &user.id, &token_hash, issued.expires_at)
            .map_err(internal)?;
    let context = context_from_login(user, session_id);

    Ok(AuthenticatedUser {
        token: issued.token,
        expires_at,
        context,
    })
}

/// Verifikasi klaim JWT lalu pastikan sesi masih aktif (belum dicabut/kedaluwarsa)
/// di database.
pub fn session_for_claims(
    client: &mut Client,
    token: &str,
    claims: &crate::auth::JwtClaims,
) -> Result<AuthContext, DomainError> {
    let token_hash = hash_session_token(token);
    // Endpoint store-scoped hanya menerima token yang memuat toko.
    let store_id = claims
        .store_id
        .as_deref()
        .ok_or_else(|| DomainError::unauthenticated("Token tidak valid atau sudah berakhir."))?;
    store::find_active_session(client, &token_hash, &claims.sub, store_id)
        .map_err(internal)?
        .ok_or_else(|| DomainError::unauthenticated("Sesi tidak valid atau sudah berakhir."))
}

pub fn authenticate(
    client: &mut Client,
    jwt: &JwtService,
    token: &str,
) -> Result<AuthContext, DomainError> {
    let claims = jwt
        .verify(token)
        .map_err(|_| DomainError::unauthenticated("Token tidak valid atau sudah berakhir."))?;
    session_for_claims(client, token, &claims)
}

pub fn logout(client: &mut Client, context: &AuthContext) -> Result<(), DomainError> {
    store::revoke_session(client, &context.session_id).map_err(internal)?;
    Ok(())
}

pub fn cleanup_sessions(client: &mut Client) -> Result<u64, DomainError> {
    store::cleanup_expired_sessions(client).map_err(internal)
}
