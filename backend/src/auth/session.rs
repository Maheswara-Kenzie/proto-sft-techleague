//! Refresh session PostgreSQL: terbitkan, rotasi, dan cabut berdasarkan hash token.
//!
//! Token refresh plaintext hanya dikirim lewat cookie; database menyimpan
//! `SHA-256` hex pada `refresh_sessions.token_hash`.

use crate::db::sqlx_pool::SqlxPool;
use crate::domain::DomainError;
use crate::users::model::User;
use crate::users::sql::{USER_COLUMNS, map_user_row};
use crate::users::validation::is_uuid;

use super::token::{generate_refresh_token, hash_session_token};

fn internal(err: impl std::fmt::Display) -> DomainError {
    DomainError::internal(format!("refresh session: {err}"))
}

fn ttl_seconds(ttl_secs: i64) -> Result<i32, DomainError> {
    i32::try_from(ttl_secs).map_err(|_| DomainError::internal("TTL refresh session tidak valid"))
}

/// Terbitkan refresh token baru untuk pengguna dan simpan hash-nya.
pub async fn create(pool: &SqlxPool, user_id: &str, ttl_secs: i64) -> Result<String, DomainError> {
    if !is_uuid(user_id) {
        return Err(DomainError::internal(
            "ID pengguna tidak valid untuk refresh session",
        ));
    }
    let ttl = ttl_seconds(ttl_secs)?;
    let token = generate_refresh_token().map_err(internal)?;
    let token_hash = hash_session_token(&token);
    sqlx::query(
        "INSERT INTO refresh_sessions (user_id, token_hash, expires_at) \
         VALUES ($1::uuid, $2::char(64), now() + ($3::int * interval '1 second'))",
    )
    .bind(user_id)
    .bind(&token_hash)
    .bind(ttl)
    .execute(pool.pool())
    .await
    .map_err(internal)?;
    Ok(token)
}

/// Rotasi refresh token aktif: cabut token lama dan terbitkan token baru dalam
/// satu transaksi. Token yang dicabut/kedaluwarsa atau milik akun nonaktif ditolak.
pub async fn rotate(
    pool: &SqlxPool,
    old_token: &str,
    ttl_secs: i64,
) -> Result<(User, String), DomainError> {
    let ttl = ttl_seconds(ttl_secs)?;
    let old_hash = hash_session_token(old_token);
    let mut tx = pool.pool().begin().await.map_err(internal)?;
    let select_sql = format!(
        "SELECT {USER_COLUMNS} FROM refresh_sessions rs \
         JOIN users u ON u.id = rs.user_id \
         WHERE rs.token_hash = $1::char(64) \
           AND rs.revoked_at IS NULL \
           AND rs.expires_at > now() \
         FOR UPDATE OF rs"
    );
    let row = sqlx::query(&select_sql)
        .bind(&old_hash)
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?;
    let Some(row) = row else {
        return Err(DomainError::unauthenticated(
            "Sesi refresh tidak valid atau sudah berakhir.",
        ));
    };
    let user = map_user_row(&row).map_err(|err| internal(err.to_string()))?;
    if !user.is_active {
        return Err(DomainError::unauthenticated(
            "Sesi refresh tidak valid atau sudah berakhir.",
        ));
    }

    let new_token = generate_refresh_token().map_err(internal)?;
    let new_hash = hash_session_token(&new_token);
    sqlx::query(
        "UPDATE refresh_sessions SET revoked_at = now() \
         WHERE token_hash = $1::char(64) AND revoked_at IS NULL",
    )
    .bind(&old_hash)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;
    sqlx::query(
        "INSERT INTO refresh_sessions (user_id, token_hash, expires_at) \
         VALUES ($1::uuid, $2::char(64), now() + ($3::int * interval '1 second'))",
    )
    .bind(&user.id)
    .bind(&new_hash)
    .bind(ttl)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok((user, new_token))
}

/// Cabut refresh session milik pengguna berdasarkan token cookie; token tidak
/// dikenal atau milik pengguna lain diabaikan.
pub async fn revoke(pool: &SqlxPool, token: &str, user_id: &str) -> Result<(), DomainError> {
    if !is_uuid(user_id) {
        return Ok(());
    }
    let token_hash = hash_session_token(token);
    sqlx::query(
        "UPDATE refresh_sessions SET revoked_at = now() \
         WHERE token_hash = $1::char(64) AND user_id = $2::uuid AND revoked_at IS NULL",
    )
    .bind(&token_hash)
    .bind(user_id)
    .execute(pool.pool())
    .await
    .map_err(internal)?;
    Ok(())
}
