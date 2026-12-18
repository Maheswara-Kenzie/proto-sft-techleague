//! Utilitas kriptografi: hash password (Argon2id) dan token sesi opaque.

use std::fmt;

use argon2::{Argon2, PasswordHasher, PasswordVerifier, password_hash::Error as PasswordHashError};
use sha2::{Digest, Sha256};

/// Panjang token sesi acak dalam byte (hex 64 karakter).
pub const TOKEN_BYTES: usize = 32;

#[derive(Debug)]
pub enum AuthError {
    HashPassword(PasswordHashError),
    PasswordVerification(PasswordHashError),
    Random(getrandom::Error),
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HashPassword(err) => write!(f, "gagal meng-hash password: {err}"),
            Self::PasswordVerification(err) => write!(f, "gagal memverifikasi password: {err}"),
            Self::Random(err) => write!(f, "gagal membuat angka acak aman: {err}"),
        }
    }
}

impl std::error::Error for AuthError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::HashPassword(err) | Self::PasswordVerification(err) => Some(err),
            Self::Random(err) => Some(err),
        }
    }
}

/// Hash password dengan Argon2id parameter default; salt acak dibuat otomatis.
pub fn hash_password(password: &str) -> Result<String, AuthError> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(AuthError::HashPassword)
}

/// `Ok(true)` bila password cocok, `Ok(false)` bila salah, `Err` bila hash rusak.
pub fn verify_password(password: &str, hash: &str) -> Result<bool, AuthError> {
    match Argon2::default().verify_password(password.as_bytes(), hash) {
        Ok(()) => Ok(true),
        Err(PasswordHashError::PasswordInvalid) => Ok(false),
        Err(err) => Err(AuthError::PasswordVerification(err)),
    }
}

/// Buat token sesi opaque acak (32 byte, hex 64 karakter).
pub fn generate_session_token() -> Result<String, AuthError> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(AuthError::Random)?;
    Ok(hex_lower(&bytes))
}

/// Hash token sesi dengan SHA-256 (hex) untuk disimpan di `user_sessions.token_hash`.
pub fn hash_session_token(token: &str) -> String {
    hex_lower(&Sha256::digest(token.as_bytes()))
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_verify_password() {
        let hash = hash_password("kata-sandi-rahasia").expect("hash harus berhasil");
        assert_ne!(hash, "kata-sandi-rahasia");
        assert!(hash.starts_with("$argon2"));

        assert!(verify_password("kata-sandi-rahasia", &hash).expect("verifikasi"));
        assert!(!verify_password("kata-sandi-salah", &hash).expect("verifikasi"));
    }

    #[test]
    fn hash_uses_random_salt() {
        let first = hash_password("sama").expect("hash pertama");
        let second = hash_password("sama").expect("hash kedua");
        assert_ne!(first, second);
        assert!(verify_password("sama", &first).expect("verifikasi"));
        assert!(verify_password("sama", &second).expect("verifikasi"));
    }

    #[test]
    fn malformed_hash_returns_error() {
        assert!(verify_password("apa-saja", "bukan-hash-argon2").is_err());
    }

    #[test]
    fn session_tokens_are_random_hex() {
        let first = generate_session_token().expect("token pertama");
        let second = generate_session_token().expect("token kedua");

        assert_eq!(first.len(), TOKEN_BYTES * 2);
        assert!(first.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }

    #[test]
    fn session_token_hash_is_deterministic() {
        let token = "token-contoh";
        let hash = hash_session_token(token);

        assert_eq!(hash.len(), 64);
        assert_eq!(hash, hash_session_token(token));
        assert_ne!(hash, hash_session_token("token-lain"));
        assert_ne!(hash, token);
    }
}
