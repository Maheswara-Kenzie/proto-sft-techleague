//! Domain inventori: service stok bersama untuk movement manual dan penjualan.

use postgres::{Client, GenericClient, Row, Transaction};
use serde_json::{Value, json};

use crate::domain::DomainError;
use crate::domain::repository::{
    row_bool, row_i32, row_opt_string, row_string,
};

pub struct MovementInput {
    pub delta: i32,
    pub reason: String,
    pub note: Option<String>,
}

pub fn validate_delta(delta_raw: i64) -> Result<i32, DomainError> {
    if delta_raw == 0 {
        return Err(DomainError::validation_field(
            "delta",
            "Delta stok tidak boleh 0.",
        ));
    }
    if delta_raw < i64::from(i32::MIN) || delta_raw > i64::from(i32::MAX) {
        return Err(DomainError::validation_field(
            "delta",
            "Delta stok di luar rentang yang diizinkan.",
        ));
    }
    Ok(delta_raw as i32)
}

pub fn validate_reason(reason: &str) -> Result<(), DomainError> {
    let valid = matches!(
        reason,
        "inbound" | "outbound" | "return" | "adjustment" | "other"
    );
    if !valid {
        return Err(DomainError::validation_field(
            "reason",
            "Alasan pergerakan stok tidak valid.",
        ));
    }
    Ok(())
}

fn movement_json(row: &Row) -> Result<Value, DomainError> {
    Ok(json!({
        "id": row_string(row, "id")?,
        "productId": row_string(row, "product_id")?,
        "delta": row_i32(row, "delta")?,
        "reason": row_string(row, "reason")?,
        "referenceType": row_opt_string(row, "reference_type")?,
        "referenceId": row_opt_string(row, "reference_id")?,
        "note": row_opt_string(row, "note")?,
        "createdAt": row_string(row, "created_at")?,
    }))
}

pub fn list_inventory(
    client: &mut Client,
    store_id: &str,
    page: i64,
    limit: i64,
    offset: i64,
    low_stock: Option<bool>,
    is_active: Option<bool>,
) -> Result<Value, DomainError> {
    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total
             FROM inventory i
             JOIN products p ON p.id = i.product_id
             WHERE p.store_id = $1::text::uuid
               AND ($2::boolean IS NOT TRUE OR i.quantity <= i.reorder_level)
               AND ($3::boolean IS NULL OR p.is_active = $3::boolean)",
            &[&store_id, &low_stock, &is_active],
        )
        .map_err(DomainError::from)?
        .try_get("total")
        .map_err(|err| DomainError::internal(format!("kolom total: {err}")))?;

    let rows = client
        .query(
            "SELECT p.id::text AS product_id, p.sku, p.name,
                    i.quantity, i.reorder_level, p.is_active,
                    to_char(i.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at
             FROM inventory i
             JOIN products p ON p.id = i.product_id
             WHERE p.store_id = $1::text::uuid
               AND ($2::boolean IS NOT TRUE OR i.quantity <= i.reorder_level)
               AND ($3::boolean IS NULL OR p.is_active = $3::boolean)
             ORDER BY i.quantity ASC, p.sku ASC, p.id ASC
             LIMIT $4 OFFSET $5",
            &[
                &store_id,
                &low_stock,
                &is_active,
                &limit,
                &offset,
            ],
        )
        .map_err(DomainError::from)?;

    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        let quantity = row_i32(row, "quantity")?;
        let reorder_level = row_i32(row, "reorder_level")?;
        data.push(json!({
            "productId": row_string(row, "product_id")?,
            "sku": row_string(row, "sku")?,
            "name": row_string(row, "name")?,
            "quantity": quantity,
            "reorderLevel": reorder_level,
            "isLow": quantity <= reorder_level,
            "isActive": row_bool(row, "is_active")?,
            "updatedAt": row_string(row, "updated_at")?,
        }));
    }

    Ok(json!({
        "data": data,
        "meta": { "page": page, "limit": limit, "total": total }
    }))
}

fn lock_inventory<C: GenericClient>(
    client: &mut C,
    store_id: &str,
    product_id: &str,
) -> Result<Option<i32>, DomainError> {
    let row = client
        .query_opt(
            "SELECT i.quantity
             FROM inventory i
             JOIN products p ON p.id = i.product_id
             WHERE i.product_id = $1::text::uuid AND p.store_id = $2::text::uuid
             FOR UPDATE OF i",
            &[&product_id, &store_id],
        )
        .map_err(DomainError::from)?;
    row.as_ref().map(|row| row_i32(row, "quantity")).transpose()
}

pub fn create_movement(
    client: &mut Client,
    store_id: &str,
    user_id: &str,
    product_id: &str,
    input: MovementInput,
) -> Result<Value, DomainError> {
    let delta = validate_delta(i64::from(input.delta))?;
    validate_reason(&input.reason)?;
    let mut tx = client.transaction().map_err(DomainError::from)?;
    let Some(current) = lock_inventory(&mut tx, store_id, product_id)? else {
        return Err(DomainError::not_found("Produk tidak ditemukan."));
    };
    let new_quantity = i64::from(current) + i64::from(delta);
    if new_quantity < 0 {
        return Err(DomainError::insufficient_stock("Stok tidak mencukupi."));
    }
    if new_quantity > i64::from(i32::MAX) {
        return Err(DomainError::validation_field(
            "delta",
            "Jumlah stok melebihi batas maksimum.",
        ));
    }
    let new_quantity = new_quantity as i32;
    tx.execute(
        "UPDATE inventory SET quantity = $2 WHERE product_id = $1::text::uuid",
        &[&product_id, &new_quantity],
    )
    .map_err(DomainError::from)?;
    let movement_row = tx
        .query_one(
            "INSERT INTO stock_movements (product_id, delta, reason, note, created_by)
             VALUES ($1::text::uuid, $2, $3, $4, $5::text::uuid)
             RETURNING id::text AS id, product_id::text AS product_id, delta, reason,
                       reference_type, reference_id::text AS reference_id, note,
                       to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at",
            &[&product_id, &delta, &input.reason, &input.note, &user_id],
        )
        .map_err(DomainError::from)?;
    let movement = movement_json(&movement_row)?;
    tx.commit().map_err(DomainError::from)?;
    Ok(json!({ "movement": movement, "quantity": new_quantity }))
}

/// Kurangi stok untuk pesanan yang dikirim. `items` harus sudah diurutkan berdasarkan
/// `product_id` agar urutan penguncian baris konsisten dan bebas deadlock.
pub fn deduct_for_sale(
    tx: &mut Transaction<'_>,
    store_id: &str,
    user_id: &str,
    order_id: &str,
    items: &[(String, i32)],
) -> Result<(), DomainError> {
    for (product_id, quantity) in items {
        let Some(current) = lock_inventory(tx, store_id, product_id)? else {
            return Err(DomainError::internal(
                "inventori produk pada pesanan tidak ditemukan",
            ));
        };
        let new_quantity = i64::from(current) - i64::from(*quantity);
        if new_quantity < 0 {
            return Err(DomainError::insufficient_stock(
                "Stok tidak mencukupi untuk mengirim pesanan.",
            ));
        }
        let new_quantity = new_quantity as i32;
        tx.execute(
            "UPDATE inventory SET quantity = $2 WHERE product_id = $1::text::uuid",
            &[product_id, &new_quantity],
        )
        .map_err(DomainError::from)?;
        let delta = -*quantity;
        tx.execute(
            "INSERT INTO stock_movements
                (product_id, delta, reason, reference_type, reference_id, created_by)
             VALUES ($1::text::uuid, $2, 'sale', 'order', $3::text::uuid, $4::text::uuid)",
            &[product_id, &delta, &order_id, &user_id],
        )
        .map_err(DomainError::from)?;
    }
    Ok(())
}

pub fn list_movements(
    client: &mut Client,
    store_id: &str,
    product_id: &str,
    page: i64,
    limit: i64,
    offset: i64,
) -> Result<Value, DomainError> {
    let exists = client
        .query_opt(
            "SELECT 1 FROM products WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
            &[&product_id, &store_id],
        )
        .map_err(DomainError::from)?;
    if exists.is_none() {
        return Err(DomainError::not_found("Produk tidak ditemukan."));
    }
    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total FROM stock_movements WHERE product_id = $1::text::uuid",
            &[&product_id],
        )
        .map_err(DomainError::from)?
        .try_get("total")
        .map_err(|err| DomainError::internal(format!("kolom total: {err}")))?;
    let rows = client
        .query(
            "SELECT id::text AS id, product_id::text AS product_id, delta, reason,
                    reference_type, reference_id::text AS reference_id, note,
                    to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
             FROM stock_movements
             WHERE product_id = $1::text::uuid
             ORDER BY stock_movements.created_at DESC, stock_movements.id DESC
             LIMIT $2 OFFSET $3",
            &[&product_id, &limit, &offset],
        )
        .map_err(DomainError::from)?;
    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(movement_json(row)?);
    }
    Ok(json!({
        "data": data,
        "meta": { "page": page, "limit": limit, "total": total }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_delta_and_reason() {
        assert_eq!(validate_delta(10), Ok(10));
        assert_eq!(validate_delta(-5), Ok(-5));
        assert!(validate_delta(0).is_err());
        assert!(validate_delta(i64::from(i32::MAX) + 1).is_err());
        assert!(validate_reason("inbound").is_ok());
        assert!(validate_reason("sale").is_err());
        assert!(validate_reason("lainnya").is_err());
    }
}
