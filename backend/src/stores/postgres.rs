//! Repository toko dan keanggotaan toko berbasis SQLx/PostgreSQL (AXUM-07).
//!
//! Query selalu parameterized. Keanggotaan hanya dibaca dari `store_members`;
//! kolom legacy `users.store_id`/`users.role` tidak pernah dipakai.

use std::sync::Arc;

use sqlx::Row;
use sqlx::postgres::PgRow;

use crate::db::sqlx_pool::SqlxPool;
use crate::users::model::{StoreMembership, StoreRole};
use crate::users::validation::is_uuid;

use super::model::Store;
use super::repository::{
    StoreMembershipRepository, StoreRepository, StoreRepositoryError, StoreRepositoryFuture,
};

const MAX_ERROR_DETAIL_CHARS: usize = 300;

const STORE_COLUMNS: &str = "s.id::text AS id, s.name, s.category_id, \
    to_char(s.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at, \
    to_char(s.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at";

const MEMBERSHIP_COLUMNS: &str = "sm.id::text AS id, sm.user_id::text AS user_id, \
    sm.store_id::text AS store_id, sm.role, \
    to_char(sm.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at, \
    to_char(sm.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at";

fn sanitize_detail(detail: &str) -> String {
    let sanitized = detail.trim();
    if sanitized.chars().count() > MAX_ERROR_DETAIL_CHARS {
        let mut truncated: String = sanitized.chars().take(MAX_ERROR_DETAIL_CHARS).collect();
        truncated.push('…');
        truncated
    } else {
        sanitized.to_owned()
    }
}

fn map_sqlx_error(err: sqlx::Error) -> StoreRepositoryError {
    StoreRepositoryError::Backend(format!(
        "query toko gagal: {}",
        sanitize_detail(&err.to_string())
    ))
}

fn map_store_row(row: &PgRow) -> Result<Store, StoreRepositoryError> {
    let category_id: i16 = row.try_get("category_id").map_err(|err| {
        StoreRepositoryError::Backend(format!("kolom category_id toko tidak valid: {err}"))
    })?;
    Ok(Store {
        id: row.try_get("id").map_err(|err| {
            StoreRepositoryError::Backend(format!("kolom id toko tidak valid: {err}"))
        })?,
        name: row.try_get("name").map_err(|err| {
            StoreRepositoryError::Backend(format!("kolom name toko tidak valid: {err}"))
        })?,
        category_id,
        created_at: row.try_get("created_at").map_err(|err| {
            StoreRepositoryError::Backend(format!("kolom created_at toko tidak valid: {err}"))
        })?,
        updated_at: row.try_get("updated_at").map_err(|err| {
            StoreRepositoryError::Backend(format!("kolom updated_at toko tidak valid: {err}"))
        })?,
    })
}

fn map_membership_row(row: &PgRow) -> Result<StoreMembership, StoreRepositoryError> {
    let role_raw: String = row.try_get("role").map_err(|err| {
        StoreRepositoryError::Backend(format!("kolom role keanggotaan tidak valid: {err}"))
    })?;
    let role = StoreRole::parse(&role_raw).ok_or_else(|| {
        StoreRepositoryError::Backend("role keanggotaan toko tidak valid".to_owned())
    })?;
    Ok(StoreMembership {
        id: row.try_get("id").map_err(|err| {
            StoreRepositoryError::Backend(format!("kolom id keanggotaan tidak valid: {err}"))
        })?,
        user_id: row.try_get("user_id").map_err(|err| {
            StoreRepositoryError::Backend(format!("kolom user_id keanggotaan tidak valid: {err}"))
        })?,
        store_id: row.try_get("store_id").map_err(|err| {
            StoreRepositoryError::Backend(format!("kolom store_id keanggotaan tidak valid: {err}"))
        })?,
        role,
        created_at: row.try_get("created_at").map_err(|err| {
            StoreRepositoryError::Backend(format!(
                "kolom created_at keanggotaan tidak valid: {err}"
            ))
        })?,
        updated_at: row.try_get("updated_at").map_err(|err| {
            StoreRepositoryError::Backend(format!(
                "kolom updated_at keanggotaan tidak valid: {err}"
            ))
        })?,
    })
}

pub struct PostgresStoreMembershipRepository {
    pool: Arc<SqlxPool>,
}

impl PostgresStoreMembershipRepository {
    pub fn new(pool: Arc<SqlxPool>) -> Self {
        Self { pool }
    }

    fn pool(&self) -> &sqlx::PgPool {
        self.pool.pool()
    }
}

impl StoreMembershipRepository for PostgresStoreMembershipRepository {
    fn find_membership(
        &self,
        user_id: &str,
        store_id: &str,
    ) -> StoreRepositoryFuture<'_, Option<StoreMembership>> {
        let user_id = user_id.to_owned();
        let store_id = store_id.to_owned();
        Box::pin(async move {
            if !is_uuid(&user_id) || !is_uuid(&store_id) {
                return Ok(None);
            }
            let sql = format!(
                "SELECT {MEMBERSHIP_COLUMNS} FROM store_members sm \
                 WHERE sm.user_id = $1::uuid AND sm.store_id = $2::uuid LIMIT 1"
            );
            let row = sqlx::query(&sql)
                .bind(&user_id)
                .bind(&store_id)
                .fetch_optional(self.pool())
                .await
                .map_err(map_sqlx_error)?;
            row.as_ref().map(map_membership_row).transpose()
        })
    }
}

pub struct PostgresStoreRepository {
    pool: Arc<SqlxPool>,
}

impl PostgresStoreRepository {
    pub fn new(pool: Arc<SqlxPool>) -> Self {
        Self { pool }
    }

    fn pool(&self) -> &sqlx::PgPool {
        self.pool.pool()
    }
}

impl StoreRepository for PostgresStoreRepository {
    fn find_by_id(&self, store_id: &str) -> StoreRepositoryFuture<'_, Option<Store>> {
        let store_id = store_id.to_owned();
        Box::pin(async move {
            if !is_uuid(&store_id) {
                return Ok(None);
            }
            let sql = format!("SELECT {STORE_COLUMNS} FROM stores s WHERE s.id = $1::uuid LIMIT 1");
            let row = sqlx::query(&sql)
                .bind(&store_id)
                .fetch_optional(self.pool())
                .await
                .map_err(map_sqlx_error)?;
            row.as_ref().map(map_store_row).transpose()
        })
    }

    fn update_name(&self, store_id: &str, name: &str) -> StoreRepositoryFuture<'_, Option<Store>> {
        let store_id = store_id.to_owned();
        let name = name.to_owned();
        Box::pin(async move {
            if !is_uuid(&store_id) {
                return Ok(None);
            }
            let sql = format!(
                "UPDATE stores AS s SET name = $2, updated_at = now() \
                 WHERE s.id = $1::uuid RETURNING {STORE_COLUMNS}"
            );
            let row = sqlx::query(&sql)
                .bind(&store_id)
                .bind(&name)
                .fetch_optional(self.pool())
                .await
                .map_err(map_sqlx_error)?;
            row.as_ref().map(map_store_row).transpose()
        })
    }
}
