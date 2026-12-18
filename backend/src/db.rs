//! Koneksi dan verifikasi kesiapan skema PostgreSQL.

use std::fmt;

use postgres::{Client, NoTls};

/// Tabel yang harus ada setelah `backend/migrations/0001_init_schema.sql` diterapkan.
pub const CORE_TABLES: [&str; 13] = [
    "store_categories",
    "stores",
    "users",
    "user_sessions",
    "products",
    "inventory",
    "stock_movements",
    "orders",
    "order_items",
    "qc_sops",
    "qc_sop_items",
    "qc_inspections",
    "qc_inspection_checks",
];

/// Jumlah minimum kategori hasil seed `0002_seed_store_categories.sql`.
pub const MIN_CATEGORIES: i64 = 6;

#[derive(Debug)]
pub enum DbError {
    Connect(postgres::Error),
    Query(postgres::Error),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connect(err) => write!(f, "gagal terhubung ke PostgreSQL: {err}"),
            Self::Query(err) => write!(f, "query verifikasi PostgreSQL gagal: {err}"),
        }
    }
}

impl std::error::Error for DbError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Connect(err) | Self::Query(err) => Some(err),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemaStatus {
    pub tables_found: i64,
    pub tables_expected: i64,
    pub categories: i64,
}

impl SchemaStatus {
    pub fn is_ready(&self) -> bool {
        self.tables_found == self.tables_expected && self.categories >= MIN_CATEGORIES
    }
}

/// Buka satu koneksi sinkron ke PostgreSQL.
pub fn connect(database_url: &str) -> Result<Client, DbError> {
    Client::connect(database_url, NoTls).map_err(DbError::Connect)
}

/// Pastikan tabel inti ada dan seed kategori sudah diterapkan.
pub fn verify_schema(client: &mut Client) -> Result<SchemaStatus, DbError> {
    let expected: &[&str] = &CORE_TABLES;
    let inspection = client
        .query_one(
            "SELECT
                count(*) FILTER (WHERE tablename = ANY($1))::bigint AS tables_found,
                coalesce(bool_or(tablename = 'store_categories'), false) AS has_categories
             FROM pg_tables
             WHERE schemaname = 'public'",
            &[&expected],
        )
        .map_err(DbError::Query)?;

    let tables_found: i64 = inspection.try_get("tables_found").map_err(DbError::Query)?;
    let has_categories: bool = inspection
        .try_get("has_categories")
        .map_err(DbError::Query)?;

    let categories: i64 = if has_categories {
        let row = client
            .query_one(
                "SELECT (SELECT count(*) FROM store_categories)::bigint AS categories",
                &[],
            )
            .map_err(DbError::Query)?;
        row.try_get("categories").map_err(DbError::Query)?
    } else {
        0
    };

    Ok(SchemaStatus {
        tables_found,
        tables_expected: CORE_TABLES.len() as i64,
        categories,
    })
}
