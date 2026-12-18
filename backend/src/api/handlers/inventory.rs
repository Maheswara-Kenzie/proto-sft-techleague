//! Endpoint inventori: daftar stok, penyesuaian stok, riwayat pergerakan.

use postgres::Row;
use serde_json::{Value, json};

use crate::api::error::ApiError;
use crate::api::handlers::AuthContext;
use crate::api::http::{Request, Response};
use crate::api::util::{row_bool, row_i32, row_opt_string, row_string};
use crate::api::validate::{
    Pagination, optional_nullable_string, parse_bool_query, required_i64, required_string,
    validate_uuid,
};

fn movement_json(row: &Row) -> Result<Value, ApiError> {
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
    client: &mut postgres::Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let pagination = Pagination::from_request(request)?;
    let low_stock = parse_bool_query(request, "lowStock")?;
    let is_active = parse_bool_query(request, "isActive")?;

    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total
             FROM inventory i
             JOIN products p ON p.id = i.product_id
             WHERE p.store_id = $1::text::uuid
               AND ($2::boolean IS NOT TRUE OR i.quantity <= i.reorder_level)
               AND ($3::boolean IS NULL OR p.is_active = $3::boolean)",
            &[&auth.store_id, &low_stock, &is_active],
        )
        .map_err(ApiError::db)?
        .try_get("total")
        .map_err(|err| ApiError::internal(format!("kolom total: {err}")))?;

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
                &auth.store_id,
                &low_stock,
                &is_active,
                &pagination.limit,
                &pagination.offset,
            ],
        )
        .map_err(ApiError::db)?;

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

    Ok(Response::json(
        200,
        json!({
            "data": data,
            "meta": {
                "page": pagination.page,
                "limit": pagination.limit,
                "total": total,
            }
        }),
    ))
}

pub fn create_movement(
    client: &mut postgres::Client,
    auth: &AuthContext,
    raw_product_id: &str,
    request: &Request,
) -> Result<Response, ApiError> {
    let product_id = validate_uuid(raw_product_id, "productId")?;
    let object = request.json_object()?;
    let delta_raw = required_i64(&object, "delta", "Delta stok")?;
    if delta_raw == 0 {
        return Err(ApiError::validation_field(
            "delta",
            "Delta stok tidak boleh 0.",
        ));
    }
    if delta_raw < i64::from(i32::MIN) || delta_raw > i64::from(i32::MAX) {
        return Err(ApiError::validation_field(
            "delta",
            "Delta stok di luar rentang yang diizinkan.",
        ));
    }
    let delta = delta_raw as i32;
    let reason = required_string(&object, "reason", "Alasan")?;
    let valid_reason = matches!(
        reason.as_str(),
        "inbound" | "outbound" | "return" | "adjustment" | "other"
    );
    if !valid_reason {
        return Err(ApiError::validation_field(
            "reason",
            "Alasan pergerakan stok tidak valid.",
        ));
    }
    let note = optional_nullable_string(&object, "note", "Catatan")?.flatten();

    let mut tx = client.transaction().map_err(ApiError::db)?;
    let row = tx
        .query_opt(
            "SELECT i.quantity
             FROM inventory i
             JOIN products p ON p.id = i.product_id
             WHERE i.product_id = $1::text::uuid AND p.store_id = $2::text::uuid
             FOR UPDATE OF i",
            &[&product_id, &auth.store_id],
        )
        .map_err(ApiError::db)?;
    let Some(row) = row else {
        return Err(ApiError::not_found("Produk tidak ditemukan."));
    };
    let current = row_i32(&row, "quantity")?;
    let new_quantity = i64::from(current) + i64::from(delta);
    if new_quantity < 0 {
        return Err(ApiError::insufficient_stock("Stok tidak mencukupi."));
    }
    if new_quantity > i64::from(i32::MAX) {
        return Err(ApiError::validation_field(
            "delta",
            "Jumlah stok melebihi batas maksimum.",
        ));
    }
    let new_quantity = new_quantity as i32;

    tx.execute(
        "UPDATE inventory SET quantity = $2 WHERE product_id = $1::text::uuid",
        &[&product_id, &new_quantity],
    )
    .map_err(ApiError::db)?;

    let movement_row = tx
        .query_one(
            "INSERT INTO stock_movements (product_id, delta, reason, note, created_by)
             VALUES ($1::text::uuid, $2, $3, $4, $5::text::uuid)
             RETURNING id::text AS id, product_id::text AS product_id, delta, reason,
                       reference_type, reference_id::text AS reference_id, note,
                       to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at",
            &[
                &product_id,
                &delta,
                &reason,
                &note,
                &auth.user_id,
            ],
        )
        .map_err(ApiError::db)?;
    let movement = movement_json(&movement_row)?;
    tx.commit().map_err(ApiError::db)?;

    Ok(Response::json(
        201,
        json!({
            "movement": movement,
            "quantity": new_quantity,
        }),
    ))
}

pub fn list_movements(
    client: &mut postgres::Client,
    auth: &AuthContext,
    raw_product_id: &str,
    request: &Request,
) -> Result<Response, ApiError> {
    let product_id = validate_uuid(raw_product_id, "productId")?;
    let pagination = Pagination::from_request(request)?;

    let exists = client
        .query_opt(
            "SELECT 1 FROM products WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
            &[&product_id, &auth.store_id],
        )
        .map_err(ApiError::db)?;
    if exists.is_none() {
        return Err(ApiError::not_found("Produk tidak ditemukan."));
    }

    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total FROM stock_movements WHERE product_id = $1::text::uuid",
            &[&product_id],
        )
        .map_err(ApiError::db)?
        .try_get("total")
        .map_err(|err| ApiError::internal(format!("kolom total: {err}")))?;

    let rows = client
        .query(
            "SELECT id::text AS id, product_id::text AS product_id, delta, reason,
                    reference_type, reference_id::text AS reference_id, note,
                    to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
             FROM stock_movements
             WHERE product_id = $1::text::uuid
             ORDER BY stock_movements.created_at DESC, stock_movements.id DESC
             LIMIT $2 OFFSET $3",
            &[&product_id, &pagination.limit, &pagination.offset],
        )
        .map_err(ApiError::db)?;

    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(movement_json(row)?);
    }

    Ok(Response::json(
        200,
        json!({
            "data": data,
            "meta": {
                "page": pagination.page,
                "limit": pagination.limit,
                "total": total,
            }
        }),
    ))
}
