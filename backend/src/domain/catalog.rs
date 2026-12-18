//! Domain katalog produk: validasi aturan bisnis dan service CRUD produk.

use postgres::{Client, GenericClient, Row};
use serde_json::{Value, json};

use crate::domain::DomainError;
use crate::domain::repository::{
    is_unique_violation, row_bool, row_i32, row_i64, row_opt_string, row_string,
};

const PRODUCT_SELECT: &str = "p.id::text AS id, p.sku, p.name, p.description, p.price, p.is_active,
    i.quantity AS stock_quantity, i.reorder_level,
    to_char(p.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
    to_char(p.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at";

pub struct NewProduct {
    pub sku: String,
    pub name: String,
    pub description: Option<String>,
    pub price: i64,
    pub reorder_level: i32,
}

pub struct UpdateProduct {
    pub sku: Option<String>,
    pub name: Option<String>,
    /// `Some(None)` menghapus deskripsi; `Some(Some(v))` mengisi; `None` tidak diubah.
    pub description: Option<Option<String>>,
    pub price: Option<i64>,
    pub is_active: Option<bool>,
    pub reorder_level: Option<i32>,
}

pub fn validate_price(price: i64) -> Result<i64, DomainError> {
    if price < 0 {
        return Err(DomainError::validation_field(
            "price",
            "Harga tidak boleh negatif.",
        ));
    }
    Ok(price)
}

pub fn validate_reorder_level(value: i64) -> Result<i32, DomainError> {
    if !(0..=i64::from(i32::MAX)).contains(&value) {
        return Err(DomainError::validation_field(
            "reorderLevel",
            "Batas stok minimum harus bilangan bulat 0 atau lebih.",
        ));
    }
    Ok(value as i32)
}

fn product_json(row: &Row) -> Result<Value, DomainError> {
    Ok(json!({
        "id": row_string(row, "id")?,
        "sku": row_string(row, "sku")?,
        "name": row_string(row, "name")?,
        "description": row_opt_string(row, "description")?,
        "price": row_i64(row, "price")?,
        "isActive": row_bool(row, "is_active")?,
        "stockQuantity": row_i32(row, "stock_quantity")?,
        "reorderLevel": row_i32(row, "reorder_level")?,
        "createdAt": row_string(row, "created_at")?,
        "updatedAt": row_string(row, "updated_at")?,
    }))
}

fn fetch_product<C: GenericClient>(
    client: &mut C,
    store_id: &str,
    product_id: &str,
) -> Result<Option<Value>, DomainError> {
    let row = client
        .query_opt(
            &format!(
                "SELECT {PRODUCT_SELECT}
                 FROM products p
                 JOIN inventory i ON i.product_id = p.id
                 WHERE p.id = $1::text::uuid AND p.store_id = $2::text::uuid"
            ),
            &[&product_id, &store_id],
        )
        .map_err(DomainError::from)?;
    row.as_ref().map(product_json).transpose()
}

pub fn list_products(
    client: &mut Client,
    store_id: &str,
    page: i64,
    limit: i64,
    offset: i64,
    search: Option<&str>,
    is_active: Option<bool>,
) -> Result<Value, DomainError> {
    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total
             FROM products p
             WHERE p.store_id = $1::text::uuid
               AND ($2::text IS NULL
                    OR position(lower($2::text) in lower(p.sku)) > 0
                    OR position(lower($2::text) in lower(p.name)) > 0)
               AND ($3::boolean IS NULL OR p.is_active = $3::boolean)",
            &[&store_id, &search, &is_active],
        )
        .map_err(DomainError::from)?
        .try_get("total")
        .map_err(|err| DomainError::internal(format!("kolom total: {err}")))?;

    let rows = client
        .query(
            &format!(
                "SELECT {PRODUCT_SELECT}
                 FROM products p
                 JOIN inventory i ON i.product_id = p.id
                 WHERE p.store_id = $1::text::uuid
                   AND ($2::text IS NULL
                        OR position(lower($2::text) in lower(p.sku)) > 0
                        OR position(lower($2::text) in lower(p.name)) > 0)
                   AND ($3::boolean IS NULL OR p.is_active = $3::boolean)
                 ORDER BY p.created_at DESC, p.id DESC
                 LIMIT $4 OFFSET $5"
            ),
            &[&store_id, &search, &is_active, &limit, &offset],
        )
        .map_err(DomainError::from)?;

    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(product_json(row)?);
    }
    Ok(json!({
        "data": data,
        "meta": { "page": page, "limit": limit, "total": total }
    }))
}

pub fn create_product(
    client: &mut Client,
    store_id: &str,
    input: NewProduct,
) -> Result<Value, DomainError> {
    let price = validate_price(input.price)?;
    let reorder_level = validate_reorder_level(i64::from(input.reorder_level))?;
    let mut tx = client.transaction().map_err(DomainError::from)?;
    let row = match tx.query_one(
        "INSERT INTO products (store_id, sku, name, description, price)
         VALUES ($1::text::uuid, $2, $3, $4, $5)
         RETURNING id::text AS id",
        &[
            &store_id,
            &input.sku,
            &input.name,
            &input.description,
            &price,
        ],
    ) {
        Ok(row) => row,
        Err(err) if is_unique_violation(&err) => {
            return Err(DomainError::conflict("SKU sudah digunakan."));
        }
        Err(err) => return Err(DomainError::from(err)),
    };
    let product_id = row_string(&row, "id")?;
    tx.execute(
        "INSERT INTO inventory (product_id, quantity, reorder_level)
         VALUES ($1::text::uuid, 0, $2)",
        &[&product_id, &reorder_level],
    )
    .map_err(DomainError::from)?;
    let product = fetch_product(&mut tx, store_id, &product_id)?
        .ok_or_else(|| DomainError::internal("produk baru tidak ditemukan"))?;
    tx.commit().map_err(DomainError::from)?;
    Ok(product)
}

pub fn product_detail(
    client: &mut Client,
    store_id: &str,
    product_id: &str,
) -> Result<Option<Value>, DomainError> {
    fetch_product(client, store_id, product_id)
}

pub fn update_product(
    client: &mut Client,
    store_id: &str,
    product_id: &str,
    input: UpdateProduct,
) -> Result<Value, DomainError> {
    if let Some(price) = input.price {
        validate_price(price)?;
    }
    let (description_sent, description_value) = match input.description {
        Some(value) => (true, value),
        None => (false, None),
    };
    let mut tx = client.transaction().map_err(DomainError::from)?;
    let exists = tx
        .query_opt(
            "SELECT 1 FROM products WHERE id = $1::text::uuid AND store_id = $2::text::uuid FOR UPDATE",
            &[&product_id, &store_id],
        )
        .map_err(DomainError::from)?;
    if exists.is_none() {
        return Err(DomainError::not_found("Produk tidak ditemukan."));
    }

    let result = tx.execute(
        "UPDATE products
         SET sku = COALESCE($3::text, sku),
             name = COALESCE($4::text, name),
             description = CASE WHEN $5::boolean THEN $6::text ELSE description END,
             price = COALESCE($7::bigint, price),
             is_active = COALESCE($8::boolean, is_active)
         WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
        &[
            &product_id,
            &store_id,
            &input.sku,
            &input.name,
            &description_sent,
            &description_value,
            &input.price,
            &input.is_active,
        ],
    );
    match result {
        Ok(_) => {}
        Err(err) if is_unique_violation(&err) => {
            return Err(DomainError::conflict("SKU sudah digunakan."));
        }
        Err(err) => return Err(DomainError::from(err)),
    }

    if let Some(reorder_level) = input.reorder_level {
        let reorder_level = validate_reorder_level(i64::from(reorder_level))?;
        tx.execute(
            "UPDATE inventory SET reorder_level = $2 WHERE product_id = $1::text::uuid",
            &[&product_id, &reorder_level],
        )
        .map_err(DomainError::from)?;
    }

    let product = fetch_product(&mut tx, store_id, product_id)?
        .ok_or_else(|| DomainError::internal("produk tidak ditemukan setelah update"))?;
    tx.commit().map_err(DomainError::from)?;
    Ok(product)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_price_and_reorder_bounds() {
        assert_eq!(validate_price(0), Ok(0));
        assert_eq!(validate_price(150_000), Ok(150_000));
        assert!(matches!(
            validate_price(-1),
            Err(DomainError::Validation { .. })
        ));
        assert_eq!(validate_reorder_level(0), Ok(0));
        assert_eq!(
            validate_reorder_level(i64::from(i32::MAX)),
            Ok(i32::MAX)
        );
        assert!(validate_reorder_level(-1).is_err());
        assert!(validate_reorder_level(i64::from(i32::MAX) + 1).is_err());
    }
}
