//! Model domain toko (tanpa ketergantungan HTTP/Axum).
//!
//! Representasi keanggotaan (`StoreMembership`) dan role toko (`StoreRole`)
//! berada di `crate::users::model` dan dipakai bersama oleh lapisan otorisasi.

/// Data toko yang boleh dibaca oleh anggota toko.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    pub id: String,
    pub name: String,
    pub category_id: i16,
    pub created_at: String,
    pub updated_at: String,
}
