//! Modul autentikasi: password Argon2id, JWT HS256, rate limit, dan service sesi.

use std::fmt;

use serde_json::{Value, json};

pub mod account;
pub mod dto;
pub mod password;
pub mod rate_limit;
pub mod service;
pub mod session;
pub mod store;
pub mod token;

pub use password::{
    dummy_verify_password, dummy_verify_password_async, hash_password, hash_password_async,
    verify_password, verify_password_async, warm_dummy_password_hash,
};
pub use rate_limit::RateLimiter;
pub use service::{AuthenticatedUser, cleanup_sessions};
pub use token::{
    IssuedToken, JwtClaims, JwtService, generate_refresh_token, hash_session_token, unix_now,
};

/// Konteks user+toko terautentikasi; tidak bergantung pada tipe HTTP.
#[derive(Debug, Clone)]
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
    pub fn user_json(&self) -> Value {
        user_json(
            &self.user_id,
            &self.full_name,
            &self.email,
            self.username.as_deref(),
            &self.role,
        )
    }

    pub fn store_json(&self) -> Value {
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
) -> Value {
    json!({
        "id": id,
        "fullName": full_name,
        "email": email,
        "username": username,
        "role": role,
    })
}

pub fn store_json(id: &str, name: &str, category_code: &str, category_name: &str) -> Value {
    json!({
        "id": id,
        "name": name,
        "categoryCode": category_code,
        "categoryName": category_name,
    })
}

#[derive(Debug)]
pub enum AuthError {
    HashPassword(argon2::password_hash::Error),
    PasswordVerification(argon2::password_hash::Error),
    Random(getrandom::Error),
    InvalidSecret,
    Signing,
    MalformedToken,
    InvalidSignature,
    TokenExpired,
    InvalidClaims,
    TaskJoin,
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HashPassword(err) => write!(f, "gagal meng-hash password: {err}"),
            Self::PasswordVerification(err) => write!(f, "gagal memverifikasi password: {err}"),
            Self::Random(err) => write!(f, "gagal membuat angka acak aman: {err}"),
            Self::InvalidSecret => write!(f, "JWT secret minimal 32 byte"),
            Self::Signing => write!(f, "gagal menandatangani token"),
            Self::MalformedToken => write!(f, "token tidak valid"),
            Self::InvalidSignature => write!(f, "tanda tangan token tidak valid"),
            Self::TokenExpired => write!(f, "token sudah kedaluwarsa"),
            Self::InvalidClaims => write!(f, "klaim token tidak valid"),
            Self::TaskJoin => write!(f, "task pemrosesan password gagal dijalankan"),
        }
    }
}

impl std::error::Error for AuthError {}
