//! Migration ledger dan runner sederhana untuk migrasi SQL bernomor.

use postgres::Client;
use sha2::{Digest, Sha256};

use crate::db::{CORE_TABLES, DbError, MIN_CATEGORIES};

pub struct Migration {
    pub version: &'static str,
    pub sql: &'static str,
}

pub const MIGRATIONS: [Migration; 3] = [
    Migration {
        version: "0001_init_schema.sql",
        sql: include_str!("../../migrations/0001_init_schema.sql"),
    },
    Migration {
        version: "0002_seed_store_categories.sql",
        sql: include_str!("../../migrations/0002_seed_store_categories.sql"),
    },
    Migration {
        version: "0003_integrity_constraints.sql",
        sql: include_str!("../../migrations/0003_integrity_constraints.sql"),
    },
];

pub fn latest_version() -> &'static str {
    MIGRATIONS
        .last()
        .map(|migration| migration.version)
        .unwrap_or("")
}

fn checksum(sql: &str) -> String {
    let digest = Sha256::digest(sql.as_bytes());
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn ensure_ledger(client: &mut Client) -> Result<(), DbError> {
    client
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version     text PRIMARY KEY,
                checksum    text NOT NULL,
                applied_at  timestamptz NOT NULL DEFAULT now()
            )",
        )
        .map_err(DbError::Query)
}

fn ledger_count(client: &mut Client) -> Result<i64, DbError> {
    client
        .query_one("SELECT count(*)::bigint AS total FROM schema_migrations", &[])
        .map_err(DbError::Query)?
        .try_get("total")
        .map_err(DbError::Query)
}

fn legacy_schema_state(client: &mut Client) -> Result<(bool, bool), DbError> {
    let expected: Vec<String> = CORE_TABLES.iter().map(|name| (*name).to_owned()).collect();
    let row = client
        .query_one(
            "SELECT
                EXISTS (SELECT 1 FROM pg_tables WHERE schemaname = 'public' AND tablename = 'stores') AS has_stores,
                (SELECT count(*)::bigint FROM pg_tables WHERE schemaname = 'public' AND tablename = ANY($1)) AS core_tables,
                EXISTS (SELECT 1 FROM pg_trigger WHERE tgname = 'order_items_store_integrity') AS has_integrity_migration",
            &[&expected],
        )
        .map_err(DbError::Query)?;
    let has_stores: bool = row.try_get("has_stores").map_err(DbError::Query)?;
    let has_integrity: bool = row
        .try_get("has_integrity_migration")
        .map_err(DbError::Query)?;
    let core_tables: i64 = row.try_get("core_tables").map_err(DbError::Query)?;
    if core_tables != CORE_TABLES.len() as i64 {
        return Err(DbError::Migration(format!(
            "skema lama tidak lengkap: hanya {core_tables}/{} tabel inti ditemukan",
            CORE_TABLES.len()
        )));
    }
    Ok((has_stores, has_integrity))
}

fn legacy_categories_ready(client: &mut Client) -> Result<bool, DbError> {
    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total FROM store_categories",
            &[],
        )
        .map_err(DbError::Query)?
        .try_get("total")
        .map_err(DbError::Query)?;
    Ok(total >= MIN_CATEGORIES)
}

/// Terapkan migrasi yang belum tercatat. Database kosong menjalankan semua migrasi;
/// database lama tanpa ledger dibaseline setelah invariant dasar diverifikasi.
pub fn run_migrations(client: &mut Client) -> Result<Vec<String>, DbError> {
    ensure_ledger(client)?;

    if ledger_count(client)? == 0 {
        let row = client
            .query_one(
                "SELECT EXISTS (SELECT 1 FROM pg_tables WHERE schemaname = 'public' AND tablename = 'stores') AS has_stores",
                &[],
            )
            .map_err(DbError::Query)?;
        let has_stores: bool = row.try_get("has_stores").map_err(DbError::Query)?;
        if has_stores {
            let (_has_stores, has_integrity) = legacy_schema_state(client)?;
            let mut baseline = vec![MIGRATIONS[0].version, MIGRATIONS[1].version];
            if has_integrity {
                baseline.push(MIGRATIONS[2].version);
            } else if !legacy_categories_ready(client)? {
                return Err(DbError::Migration(
                    "skema lama belum memiliki seed kategori lengkap".to_owned(),
                ));
            }
            for version in baseline {
                if let Some(migration) = MIGRATIONS.iter().find(|m| m.version == version) {
                    record_migration(client, migration)?;
                }
            }
        }
    }

    let existing: Vec<(String, String)> = client
        .query("SELECT version, checksum FROM schema_migrations", &[])
        .map_err(DbError::Query)?
        .into_iter()
        .map(|row| {
            Ok((
                row.try_get("version").map_err(DbError::Query)?,
                row.try_get("checksum").map_err(DbError::Query)?,
            ))
        })
        .collect::<Result<Vec<_>, DbError>>()?;

    for migration in &MIGRATIONS {
        let expected_checksum = checksum(migration.sql);
        if let Some((_, stored)) = existing.iter().find(|(version, _)| version == migration.version)
            && stored != &expected_checksum
        {
            return Err(DbError::Migration(format!(
                "checksum {} tidak cocok dengan ledger (file migrasi lama diubah?)",
                migration.version
            )));
        }
    }

    let mut applied_now = Vec::new();
    for migration in &MIGRATIONS {
        if existing.iter().any(|(version, _)| version == migration.version) {
            continue;
        }
        client
            .batch_execute(migration.sql)
            .map_err(|err| DbError::Migration(format!("{} gagal: {err}", migration.version)))?;
        record_migration(client, migration)?;
        applied_now.push(migration.version.to_owned());
    }
    Ok(applied_now)
}

fn record_migration(client: &mut Client, migration: &Migration) -> Result<(), DbError> {
    client
        .execute(
            "INSERT INTO schema_migrations (version, checksum) VALUES ($1, $2)
             ON CONFLICT (version) DO NOTHING",
            &[&migration.version, &checksum(migration.sql)],
        )
        .map_err(DbError::Query)?;
    Ok(())
}
