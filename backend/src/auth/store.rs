//! Repository SQL untuk autentikasi, user, toko, dan sesi.

use postgres::{GenericClient, Row};

use crate::auth::AuthContext;

pub struct LoginUser {
    pub id: String,
    pub full_name: String,
    pub email: String,
    pub username: Option<String>,
    pub password_hash: String,
    pub role: String,
    pub store_id: String,
    pub store_name: String,
    pub category_code: String,
    pub category_name: String,
}

pub struct Category {
    pub id: i16,
    pub code: String,
    pub name: String,
}

fn opt_string(row: &Row, column: &str) -> Result<Option<String>, postgres::Error> {
    row.try_get(column)
}

fn string(row: &Row, column: &str) -> Result<String, postgres::Error> {
    row.try_get(column)
}

pub fn find_category_by_code<C: GenericClient>(
    client: &mut C,
    code: &str,
) -> Result<Option<Category>, postgres::Error> {
    let row = client.query_opt(
        "SELECT id, code, name FROM store_categories WHERE code = $1",
        &[&code],
    )?;
    row.map(|row| {
        Ok(Category {
            id: row.try_get("id")?,
            code: string(&row, "code")?,
            name: string(&row, "name")?,
        })
    })
    .transpose()
}

pub fn insert_store<C: GenericClient>(
    client: &mut C,
    name: &str,
    category_id: i16,
) -> Result<String, postgres::Error> {
    let row = client.query_one(
        "INSERT INTO stores (name, category_id) VALUES ($1, $2) RETURNING id::text AS id",
        &[&name, &category_id],
    )?;
    string(&row, "id")
}

pub fn insert_user<C: GenericClient>(
    client: &mut C,
    store_id: &str,
    full_name: &str,
    email: &str,
    password_hash: &str,
) -> Result<String, postgres::Error> {
    let row = client.query_one(
        "INSERT INTO users (store_id, full_name, email, password_hash, role)
         VALUES ($1::text::uuid, $2, $3, $4, 'owner')
         RETURNING id::text AS id",
        &[&store_id, &full_name, &email, &password_hash],
    )?;
    string(&row, "id")
}

pub fn insert_session<C: GenericClient>(
    client: &mut C,
    user_id: &str,
    token_hash: &str,
    expires_at_unix: i64,
) -> Result<(String, String), postgres::Error> {
    let row = client.query_one(
        "INSERT INTO user_sessions (user_id, token_hash, expires_at)
         VALUES ($1::text::uuid, $2, 'epoch'::timestamptz + ($3::bigint * interval '1 second'))
         RETURNING id::text AS id,
                   to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at",
        &[&user_id, &token_hash, &expires_at_unix],
    )?;
    Ok((string(&row, "id")?, string(&row, "expires_at")?))
}

pub fn find_login_user<C: GenericClient>(
    client: &mut C,
    identifier: &str,
) -> Result<Option<LoginUser>, postgres::Error> {
    let row = client.query_opt(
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
    )?;
    row.map(|row| {
        Ok(LoginUser {
            id: string(&row, "user_id")?,
            full_name: string(&row, "full_name")?,
            email: string(&row, "email")?,
            username: opt_string(&row, "username")?,
            password_hash: string(&row, "password_hash")?,
            role: string(&row, "role")?,
            store_id: string(&row, "store_id")?,
            store_name: string(&row, "store_name")?,
            category_code: string(&row, "category_code")?,
            category_name: string(&row, "category_name")?,
        })
    })
    .transpose()
}

pub fn find_active_session<C: GenericClient>(
    client: &mut C,
    token_hash: &str,
    user_id: &str,
    store_id: &str,
) -> Result<Option<AuthContext>, postgres::Error> {
    let row = client.query_opt(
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
           AND s.user_id = $2::text::uuid
           AND st.id = $3::text::uuid
           AND s.revoked_at IS NULL
           AND s.expires_at > now()",
        &[&token_hash, &user_id, &store_id],
    )?;
    row.map(|row| {
        Ok(AuthContext {
            session_id: string(&row, "session_id")?,
            user_id: string(&row, "user_id")?,
            store_id: string(&row, "store_id")?,
            full_name: string(&row, "full_name")?,
            email: string(&row, "email")?,
            username: opt_string(&row, "username")?,
            role: string(&row, "role")?,
            store_name: string(&row, "store_name")?,
            category_code: string(&row, "category_code")?,
            category_name: string(&row, "category_name")?,
        })
    })
    .transpose()
}

pub fn revoke_session<C: GenericClient>(
    client: &mut C,
    session_id: &str,
) -> Result<u64, postgres::Error> {
    client.execute(
        "UPDATE user_sessions SET revoked_at = now()
         WHERE id = $1::text::uuid AND revoked_at IS NULL",
        &[&session_id],
    )
}

/// Hapus sesi kedaluwarsa dan sesi yang sudah dicabut.
pub fn cleanup_expired_sessions<C: GenericClient>(
    client: &mut C,
) -> Result<u64, postgres::Error> {
    client.execute(
        "DELETE FROM user_sessions WHERE expires_at <= now() OR revoked_at IS NOT NULL",
        &[],
    )
}
