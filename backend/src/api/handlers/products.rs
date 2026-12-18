//! Endpoint produk: list, buat, detail, ubah.

use postgres::{GenericClient, Row};
use serde_json::{Value, json};

use crate::api::error::{ApiError, is_unique_violation};
use crate::api::handlers::AuthContext;
use crate::api::http::{Request, Response};
use crate::api::util::{row_bool, row_i32, row_i64, row_opt_string, row_string};
use crate::api::validate::{
    Pagination, optional_nullable_string, parse_bool_query, required_bool, required_i64,
    required_string, required_trimmed_text, validate_sku, validate_uuid,
};

fn product_json(row: &Row) -> Result<Value, ApiError> {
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
) -> Result<Option<Value>, ApiError> {
    let row = client
        .query_opt(
            "SELECT p.id::text AS id, p.sku, p.name, p.description, p.price, p.is_active,
                    i.quantity AS stock_quantity, i.reorder_level,
                    to_char(p.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                    to_char(p.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at
             FROM products p
             JOIN inventory i ON i.product_id = p.id
             WHERE p.id = $1::text::uuid AND p.store_id = $2::text::uuid",
            &[&product_id, &store_id],
        )
        .map_err(ApiError::db)?;
    match row {
        Some(row) => Ok(Some(product_json(&row)?)),
        None => Ok(None),
    }
}

pub fn list(
    client: &mut postgres::Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let pagination = Pagination::from_request(request)?;
    let search = request
        .query_param("search")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let is_active = parse_bool_query(request, "isActive")?;

    let search_arg = search.as_deref();
    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total
             FROM products p
             WHERE p.store_id = $1::text::uuid
               AND ($2::text IS NULL
                    OR position(lower($2::text) in lower(p.sku)) > 0
                    OR position(lower($2::text) in lower(p.name)) > 0)
               AND ($3::boolean IS NULL OR p.is_active = $3::boolean)",
            &[&auth.store_id, &search_arg, &is_active],
        )
        .map_err(ApiError::db)?
        .try_get("total")
        .map_err(|err| ApiError::internal(format!("kolom total: {err}")))?;

    let rows = client
        .query(
            "SELECT p.id::text AS id, p.sku, p.name, p.description, p.price, p.is_active,
                    i.quantity AS stock_quantity, i.reorder_level,
                    to_char(p.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                    to_char(p.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at
             FROM products p
             JOIN inventory i ON i.product_id = p.id
             WHERE p.store_id = $1::text::uuid
               AND ($2::text IS NULL
                    OR position(lower($2::text) in lower(p.sku)) > 0
                    OR position(lower($2::text) in lower(p.name)) > 0)
               AND ($3::boolean IS NULL OR p.is_active = $3::boolean)
             ORDER BY p.created_at DESC, p.id DESC
             LIMIT $4 OFFSET $5",
            &[
                &auth.store_id,
                &search_arg,
                &is_active,
                &pagination.limit,
                &pagination.offset,
            ],
        )
        .map_err(ApiError::db)?;

    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(product_json(row)?);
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

pub fn create(
    client: &mut postgres::Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let object = request.json_object()?;
    let sku = validate_sku(&required_string(&object, "sku", "SKU")?)?;
    let name = required_trimmed_text(&object, "name", "Nama produk", 1, 160)?;
    let description = optional_nullable_string(&object, "description", "Deskripsi")?.flatten();
    let price = required_i64(&object, "price", "Harga")?;
    if price < 0 {
        return Err(ApiError::validation_field(
            "price",
            "Harga tidak boleh negatif.",
        ));
    }
    let reorder_level =
        optional_i64_or_absent(&object, "reorderLevel", "Batas stok minimum")?.unwrap_or_default();
    if reorder_level < 0 || reorder_level > i64::from(i32::MAX) {
        return Err(ApiError::validation_field(
            "reorderLevel",
            "Batas stok minimum harus bilangan bulat 0 atau lebih.",
        ));
    }
    let reorder_level = reorder_level as i32;

    let mut tx = client.transaction().map_err(ApiError::db)?;
    let row = match tx.query_one(
        "INSERT INTO products (store_id, sku, name, description, price)
         VALUES ($1::text::uuid, $2, $3, $4, $5)
         RETURNING id::text AS id",
        &[&auth.store_id, &sku, &name, &description, &price],
    ) {
        Ok(row) => row,
        Err(err) if is_unique_violation(&err) => {
            return Err(ApiError::conflict("SKU sudah digunakan."));
        }
        Err(err) => return Err(ApiError::db(err)),
    };
    let product_id = row_string(&row, "id")?;
    tx.execute(
        "INSERT INTO inventory (product_id, quantity, reorder_level)
         VALUES ($1::text::uuid, 0, $2)",
        &[&product_id, &reorder_level],
    )
    .map_err(ApiError::db)?;

    let product = fetch_product(&mut tx, &auth.store_id, &product_id)?
        .ok_or_else(|| ApiError::internal("produk baru tidak ditemukan"))?;
    tx.commit().map_err(ApiError::db)?;
    Ok(Response::json(201, product))
}

pub fn detail(
    client: &mut postgres::Client,
    auth: &AuthContext,
    raw_id: &str,
) -> Result<Response, ApiError> {
    let id = validate_uuid(raw_id, "id")?;
    match fetch_product(client, &auth.store_id, &id)? {
        Some(product) => Ok(Response::json(200, product)),
        None => Err(ApiError::not_found("Produk tidak ditemukan.")),
    }
}

pub fn update(
    client: &mut postgres::Client,
    auth: &AuthContext,
    raw_id: &str,
    request: &Request,
) -> Result<Response, ApiError> {
    let product_id = validate_uuid(raw_id, "id")?;
    let object = request.json_object()?;

    let sku = if object.contains_key("sku") {
        Some(validate_sku(&required_string(&object, "sku", "SKU")?)?)
    } else {
        None
    };
    let name = if object.contains_key("name") {
        Some(required_trimmed_text(
            &object,
            "name",
            "Nama produk",
            1,
            160,
        )?)
    } else {
        None
    };
    let description = optional_nullable_string(&object, "description", "Deskripsi")?;
    let (description_sent, description_value) = match description {
        Some(value) => (true, value),
        None => (false, None),
    };
    let price = if object.contains_key("price") {
        let value = required_i64(&object, "price", "Harga")?;
        if value < 0 {
            return Err(ApiError::validation_field(
                "price",
                "Harga tidak boleh negatif.",
            ));
        }
        Some(value)
    } else {
        None
    };
    let is_active = if object.contains_key("isActive") {
        Some(required_bool(&object, "isActive", "isActive")?)
    } else {
        None
    };
    let reorder_level = if object.contains_key("reorderLevel") {
        let value = required_i64(&object, "reorderLevel", "Batas stok minimum")?;
        if value < 0 || value > i64::from(i32::MAX) {
            return Err(ApiError::validation_field(
                "reorderLevel",
                "Batas stok minimum harus bilangan bulat 0 atau lebih.",
            ));
        }
        Some(value as i32)
    } else {
        None
    };

    let mut tx = client.transaction().map_err(ApiError::db)?;
    let exists = tx
        .query_opt(
            "SELECT 1 FROM products WHERE id = $1::text::uuid AND store_id = $2::text::uuid FOR UPDATE",
            &[&product_id, &auth.store_id],
        )
        .map_err(ApiError::db)?;
    if exists.is_none() {
        return Err(ApiError::not_found("Produk tidak ditemukan."));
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
            &auth.store_id,
            &sku,
            &name,
            &description_sent,
            &description_value,
            &price,
            &is_active,
        ],
    );
    match result {
        Ok(_) => {}
        Err(err) if is_unique_violation(&err) => {
            return Err(ApiError::conflict("SKU sudah digunakan."));
        }
        Err(err) => return Err(ApiError::db(err)),
    }

    if let Some(reorder_level) = reorder_level {
        tx.execute(
            "UPDATE inventory SET reorder_level = $2 WHERE product_id = $1::text::uuid",
            &[&product_id, &reorder_level],
        )
        .map_err(ApiError::db)?;
    }

    let product = fetch_product(&mut tx, &auth.store_id, &product_id)?
        .ok_or_else(|| ApiError::internal("produk tidak ditemukan setelah update"))?;
    tx.commit().map_err(ApiError::db)?;
    Ok(Response::json(200, product))
}

fn optional_i64_or_absent(
    object: &serde_json::Map<String, Value>,
    key: &str,
    label: &str,
) -> Result<Option<i64>, ApiError> {
    if !object.contains_key(key) || object.get(key).is_some_and(Value::is_null) {
        return Ok(None);
    }
    Ok(Some(required_i64(object, key, label)?))
}
