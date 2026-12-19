//! Hash dan verifikasi password Argon2id.

use std::sync::OnceLock;

use argon2::{Argon2, PasswordHasher, PasswordVerifier, password_hash::Error as PasswordHashError};

use super::AuthError;

static DUMMY_HASH: OnceLock<Option<String>> = OnceLock::new();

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

fn dummy_hash() -> Option<&'static str> {
    DUMMY_HASH
        .get_or_init(|| hash_password("techleague-dummy-password-tidak-dipakai").ok())
        .as_deref()
}

/// Inisialisasi hash dummy saat startup agar percobaan login pertama tidak lebih lambat.
pub fn warm_dummy_password_hash() {
    let _ = dummy_hash();
}

/// Jalankan verifikasi Argon2 terhadap hash dummy saat user tidak ditemukan,
/// sehingga respons login tidak membocorkan keberadaan akun lewat timing.
pub fn dummy_verify_password(password: &str) {
    if let Some(hash) = dummy_hash() {
        let _ = verify_password(password, hash);
    }
}

async fn run_blocking<T, F>(operation: F) -> Result<T, AuthError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AuthError> + Send + 'static,
{
    tokio::task::spawn_blocking(operation)
        .await
        .map_err(|_| AuthError::TaskJoin)?
}

/// Versi async dari [`hash_password`] agar Argon2 tidak memblokir worker runtime.
pub async fn hash_password_async(password: String) -> Result<String, AuthError> {
    run_blocking(move || hash_password(&password)).await
}

/// Versi async dari [`verify_password`] agar Argon2 tidak memblokir worker runtime.
pub async fn verify_password_async(password: String, hash: String) -> Result<bool, AuthError> {
    run_blocking(move || verify_password(&password, &hash)).await
}

/// Versi async dari [`dummy_verify_password`].
pub async fn dummy_verify_password_async(password: String) -> Result<(), AuthError> {
    run_blocking(move || {
        dummy_verify_password(&password);
        Ok(())
    })
    .await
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
    fn dummy_verification_runs_without_panicking() {
        dummy_verify_password("kata-sandi-apa-saja");
        dummy_verify_password("");
    }
}
