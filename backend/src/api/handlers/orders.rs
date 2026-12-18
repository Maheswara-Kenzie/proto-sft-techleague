//! Endpoint pesanan: daftar, buat, detail, ubah status/pembayaran/catatan.

use postgres::{GenericClient, Row};
use serde_json::{Map, Value, json};

use crate::api::error::ApiError;
use crate::api::handlers::AuthContext;
use crate::api::http::{Request, Response};
use crate::api::util::{row_bool, row_i32, row_i64, row_opt_string, row_string};
use crate::api::validate::{
    Pagination, optional_nullable_string, required_i64, required_string, required_trimmed_text,
    validate_uuid,
};

const ORDER_STATUSES: [&str; 6] = [
    "pending",
    "waiting_qc",
    "processing",
    "shipped",
    "completed",
    "cancelled",
];
const PAYMENT_STATUSES: [&str; 3] = ["unpaid", "paid", "refunded"];

struct ItemInput {
    product_id: String,
    quantity: i32,
    unit_price: Option<i64>,
}

fn base_order_json(row: &Row) -> Result<Map<String, Value>, ApiError> {
    let mut object = Map::new();
    object.insert("id".to_owned(), json!(row_string(row, "id")?));
    object.insert(
        "orderNumber".to_owned(),
        json!(row_string(row, "order_number")?),
    );
    object.insert(
        "customerName".to_owned(),
        json!(row_string(row, "customer_name")?),
    );
    object.insert(
        "customerPhone".to_owned(),
        json!(row_opt_string(row, "customer_phone")?),
    );
    object.insert(
        "customerAddress".to_owned(),
        json!(row_opt_string(row, "customer_address")?),
    );
    object.insert("status".to_owned(), json!(row_string(row, "status")?));
    object.insert(
        "paymentStatus".to_owned(),
        json!(row_string(row, "payment_status")?),
    );
    object.insert(
        "totalAmount".to_owned(),
        json!(row_i64(row, "total_amount")?),
    );
    object.insert("notes".to_owned(), json!(row_opt_string(row, "notes")?));
    object.insert("paidAt".to_owned(), json!(row_opt_string(row, "paid_at")?));
    object.insert(
        "createdAt".to_owned(),
        json!(row_string(row, "created_at")?),
    );
    object.insert(
        "updatedAt".to_owned(),
        json!(row_string(row, "updated_at")?),
    );
    Ok(object)
}

fn fetch_order<C: GenericClient>(
    client: &mut C,
    store_id: &str,
    order_id: &str,
) -> Result<Option<Value>, ApiError> {
    let row = client
        .query_opt(
            "SELECT o.id::text AS id, o.order_number, o.customer_name, o.customer_phone,
                    o.customer_address, o.status, o.payment_status, o.total_amount, o.notes,
                    to_char(o.paid_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS paid_at,
                    to_char(o.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                    to_char(o.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at
             FROM orders o
             WHERE o.id = $1::text::uuid AND o.store_id = $2::text::uuid",
            &[&order_id, &store_id],
        )
        .map_err(ApiError::db)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut object = base_order_json(&row)?;

    let items = client
        .query(
            "SELECT oi.id::text AS id, oi.product_id::text AS product_id,
                    p.sku, p.name, oi.quantity, oi.unit_price, oi.line_total
             FROM order_items oi
             JOIN products p ON p.id = oi.product_id
             WHERE oi.order_id = $1::text::uuid
             ORDER BY oi.created_at ASC, oi.id ASC",
            &[&order_id],
        )
        .map_err(ApiError::db)?;
    let mut item_values = Vec::with_capacity(items.len());
    for item in &items {
        item_values.push(json!({
            "id": row_string(item, "id")?,
            "productId": row_string(item, "product_id")?,
            "sku": row_string(item, "sku")?,
            "name": row_string(item, "name")?,
            "quantity": row_i32(item, "quantity")?,
            "unitPrice": row_i64(item, "unit_price")?,
            "lineTotal": row_i64(item, "line_total")?,
        }));
    }
    object.insert("items".to_owned(), Value::Array(item_values));
    Ok(Some(Value::Object(object)))
}

pub fn list(
    client: &mut postgres::Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let pagination = Pagination::from_request(request)?;
    let status = match request.query_param("status") {
        Some(value) if ORDER_STATUSES.contains(&value) => Some(value.to_owned()),
        Some(_) => {
            return Err(ApiError::validation_field(
                "status",
                "Status pesanan tidak valid.",
            ));
        }
        None => None,
    };
    let payment_status = match request.query_param("paymentStatus") {
        Some(value) if PAYMENT_STATUSES.contains(&value) => Some(value.to_owned()),
        Some(_) => {
            return Err(ApiError::validation_field(
                "paymentStatus",
                "Status pembayaran tidak valid.",
            ));
        }
        None => None,
    };
    let search = request
        .query_param("search")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let status_arg = status.as_deref();
    let payment_arg = payment_status.as_deref();
    let search_arg = search.as_deref();

    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total
             FROM orders o
             WHERE o.store_id = $1::text::uuid
               AND ($2::text IS NULL OR o.status = $2::text)
               AND ($3::text IS NULL OR o.payment_status = $3::text)
               AND ($4::text IS NULL
                    OR position(lower($4::text) in lower(o.order_number)) > 0
                    OR position(lower($4::text) in lower(o.customer_name)) > 0)",
            &[&auth.store_id, &status_arg, &payment_arg, &search_arg],
        )
        .map_err(ApiError::db)?
        .try_get("total")
        .map_err(|err| ApiError::internal(format!("kolom total: {err}")))?;

    let rows = client
        .query(
            "SELECT o.id::text AS id, o.order_number, o.customer_name, o.customer_phone,
                    o.customer_address, o.status, o.payment_status, o.total_amount, o.notes,
                    to_char(o.paid_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS paid_at,
                    to_char(o.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                    to_char(o.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at,
                    (SELECT coalesce(sum(oi.quantity), 0)::bigint
                     FROM order_items oi WHERE oi.order_id = o.id) AS item_count
             FROM orders o
             WHERE o.store_id = $1::text::uuid
               AND ($2::text IS NULL OR o.status = $2::text)
               AND ($3::text IS NULL OR o.payment_status = $3::text)
               AND ($4::text IS NULL
                    OR position(lower($4::text) in lower(o.order_number)) > 0
                    OR position(lower($4::text) in lower(o.customer_name)) > 0)
             ORDER BY o.created_at DESC, o.id DESC
             LIMIT $5 OFFSET $6",
            &[
                &auth.store_id,
                &status_arg,
                &payment_arg,
                &search_arg,
                &pagination.limit,
                &pagination.offset,
            ],
        )
        .map_err(ApiError::db)?;

    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut object = base_order_json(row)?;
        object.insert("itemCount".to_owned(), json!(row_i64(row, "item_count")?));
        data.push(Value::Object(object));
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
    let customer_name = required_trimmed_text(&object, "customerName", "Nama pelanggan", 1, 120)?;
    let customer_phone =
        match optional_nullable_string(&object, "customerPhone", "Telepon pelanggan")? {
            Some(Some(raw)) => {
                let trimmed = raw.trim();
                let length = trimmed.chars().count();
                if !(5..=30).contains(&length) {
                    return Err(ApiError::validation_field(
                        "customerPhone",
                        "Telepon pelanggan harus 5–30 karakter.",
                    ));
                }
                Some(trimmed.to_owned())
            }
            Some(None) | None => None,
        };
    let customer_address =
        optional_nullable_string(&object, "customerAddress", "Alamat pelanggan")?.flatten();
    let notes = optional_nullable_string(&object, "notes", "Catatan")?.flatten();

    let items_value = match object.get("items") {
        Some(Value::Array(items)) => items,
        Some(_) => {
            return Err(ApiError::validation_field(
                "items",
                "Item pesanan harus berupa array.",
            ));
        }
        None => {
            return Err(ApiError::validation_field(
                "items",
                "Item pesanan wajib diisi.",
            ));
        }
    };
    if items_value.is_empty() || items_value.len() > 100 {
        return Err(ApiError::validation_field(
            "items",
            "Item pesanan harus 1–100 baris.",
        ));
    }
    let mut item_inputs = Vec::with_capacity(items_value.len());
    for item in items_value {
        let Value::Object(item_object) = item else {
            return Err(ApiError::validation_field(
                "items",
                "Setiap item pesanan harus berupa objek.",
            ));
        };
        let product_id = validate_uuid(
            &required_string(item_object, "productId", "Produk")?,
            "items",
        )?;
        let quantity_raw = required_i64(item_object, "quantity", "Jumlah")?;
        if quantity_raw < 1 || quantity_raw > i64::from(i32::MAX) {
            return Err(ApiError::validation_field(
                "items",
                "Jumlah item harus bilangan bulat minimal 1.",
            ));
        }
        let unit_price = match item_object.get("unitPrice") {
            None | Some(Value::Null) => None,
            Some(_) => {
                let price = required_i64(item_object, "unitPrice", "Harga satuan")?;
                if price < 0 {
                    return Err(ApiError::validation_field(
                        "items",
                        "Harga satuan tidak boleh negatif.",
                    ));
                }
                Some(price)
            }
        };
        item_inputs.push(ItemInput {
            product_id,
            quantity: quantity_raw as i32,
            unit_price,
        });
    }

    let mut tx = client.transaction().map_err(ApiError::db)?;
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtext($1::text)::bigint)",
        &[&auth.store_id],
    )
    .map_err(ApiError::db)?;

    struct ResolvedItem {
        product_id: String,
        quantity: i32,
        unit_price: i64,
    }
    let mut resolved = Vec::with_capacity(item_inputs.len());
    let mut total_amount: i64 = 0;
    for item in &item_inputs {
        let row = tx
            .query_opt(
                "SELECT sku, price, is_active
                 FROM products
                 WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
                &[&item.product_id, &auth.store_id],
            )
            .map_err(ApiError::db)?;
        let Some(row) = row else {
            return Err(ApiError::not_found("Produk tidak ditemukan."));
        };
        if !row_bool(&row, "is_active")? {
            let sku = row_string(&row, "sku")?;
            return Err(ApiError::validation_field(
                "items",
                format!("Produk {sku} tidak aktif."),
            ));
        }
        let default_price = row_i64(&row, "price")?;
        let unit_price = item.unit_price.unwrap_or(default_price);
        let line_total = i64::from(item.quantity)
            .checked_mul(unit_price)
            .ok_or_else(|| ApiError::validation_field("items", "Total item terlalu besar."))?;
        total_amount = total_amount
            .checked_add(line_total)
            .ok_or_else(|| ApiError::validation_field("items", "Total Pesanan terlalu besar."))?;
        resolved.push(ResolvedItem {
            product_id: item.product_id.clone(),
            quantity: item.quantity,
            unit_price,
        });
    }

    let next_number: i64 = tx
        .query_one(
            "SELECT COALESCE(MAX(substring(order_number FROM '^INV-([0-9]+)$')::bigint), 0) + 1 AS next_number
             FROM orders WHERE store_id = $1::text::uuid",
            &[&auth.store_id],
        )
        .map_err(ApiError::db)?
        .try_get("next_number")
        .map_err(|err| ApiError::internal(format!("kolom next_number: {err}")))?;
    let order_number = format!("INV-{next_number}");

    let order_row = tx
        .query_one(
            "INSERT INTO orders (store_id, order_number, customer_name, customer_phone,
                                 customer_address, total_amount, notes)
             VALUES ($1::text::uuid, $2, $3, $4, $5, $6, $7)
             RETURNING id::text AS id",
            &[
                &auth.store_id,
                &order_number,
                &customer_name,
                &customer_phone,
                &customer_address,
                &total_amount,
                &notes,
            ],
        )
        .map_err(ApiError::db)?;
    let order_id = row_string(&order_row, "id")?;

    for item in &resolved {
        tx.execute(
            "INSERT INTO order_items (order_id, product_id, quantity, unit_price)
             VALUES ($1::text::uuid, $2::text::uuid, $3, $4)",
            &[
                &order_id,
                &item.product_id,
                &item.quantity,
                &item.unit_price,
            ],
        )
        .map_err(ApiError::db)?;
    }

    let order = fetch_order(&mut tx, &auth.store_id, &order_id)?
        .ok_or_else(|| ApiError::internal("pesanan baru tidak ditemukan"))?;
    tx.commit().map_err(ApiError::db)?;
    Ok(Response::json(201, order))
}

pub fn detail(
    client: &mut postgres::Client,
    auth: &AuthContext,
    raw_id: &str,
) -> Result<Response, ApiError> {
    let order_id = validate_uuid(raw_id, "id")?;
    match fetch_order(client, &auth.store_id, &order_id)? {
        Some(order) => Ok(Response::json(200, order)),
        None => Err(ApiError::not_found("Pesanan tidak ditemukan.")),
    }
}

pub fn update(
    client: &mut postgres::Client,
    auth: &AuthContext,
    raw_id: &str,
    request: &Request,
) -> Result<Response, ApiError> {
    let order_id = validate_uuid(raw_id, "id")?;
    let object = request.json_object()?;

    let requested_status = if object.contains_key("status") {
        let value = required_string(&object, "status", "Status pesanan")?;
        if !ORDER_STATUSES.contains(&value.as_str()) {
            return Err(ApiError::validation_field(
                "status",
                "Status pesanan tidak valid.",
            ));
        }
        Some(value)
    } else {
        None
    };
    let requested_payment = if object.contains_key("paymentStatus") {
        let value = required_string(&object, "paymentStatus", "Status pembayaran")?;
        if !PAYMENT_STATUSES.contains(&value.as_str()) {
            return Err(ApiError::validation_field(
                "paymentStatus",
                "Status pembayaran tidak valid.",
            ));
        }
        Some(value)
    } else {
        None
    };
    let notes = optional_nullable_string(&object, "notes", "Catatan")?;
    let (notes_sent, notes_value) = match notes {
        Some(value) => (true, value),
        None => (false, None),
    };

    let mut tx = client.transaction().map_err(ApiError::db)?;
    let row = tx
        .query_opt(
            "SELECT status, payment_status
             FROM orders
             WHERE id = $1::text::uuid AND store_id = $2::text::uuid
             FOR UPDATE",
            &[&order_id, &auth.store_id],
        )
        .map_err(ApiError::db)?;
    let Some(row) = row else {
        return Err(ApiError::not_found("Pesanan tidak ditemukan."));
    };
    let current_status = row_string(&row, "status")?;
    let current_payment = row_string(&row, "payment_status")?;

    let mut new_status = current_status.clone();
    if let Some(target) = requested_status {
        if !allowed_status_transition(&current_status, &target) {
            return Err(ApiError::invalid_transition(
                "Perubahan status pesanan tidak diizinkan.",
            ));
        }
        new_status = target;
    }

    let mut new_payment = current_payment.clone();
    if let Some(target) = requested_payment {
        let allowed = matches!(
            (current_payment.as_str(), target.as_str()),
            ("unpaid", "paid") | ("paid", "refunded")
        );
        if !allowed {
            return Err(ApiError::invalid_transition(
                "Perubahan status pembayaran tidak diizinkan.",
            ));
        }
        new_payment = target;
    }
    let mark_paid = current_payment == "unpaid" && new_payment == "paid";

    if current_status != "shipped" && new_status == "shipped" {
        let items = tx
            .query(
                "SELECT product_id::text AS product_id, quantity
                 FROM order_items
                 WHERE order_id = $1::text::uuid
                 ORDER BY created_at ASC, id ASC",
                &[&order_id],
            )
            .map_err(ApiError::db)?;
        for item in &items {
            let product_id = row_string(item, "product_id")?;
            let quantity = row_i32(item, "quantity")?;
            let inventory_row = tx
                .query_opt(
                    "SELECT i.quantity
                     FROM inventory i
                     JOIN products p ON p.id = i.product_id
                     WHERE i.product_id = $1::text::uuid AND p.store_id = $2::text::uuid
                     FOR UPDATE OF i",
                    &[&product_id, &auth.store_id],
                )
                .map_err(ApiError::db)?;
            let Some(inventory_row) = inventory_row else {
                return Err(ApiError::internal(
                    "inventori produk pada pesanan tidak ditemukan",
                ));
            };
            let current_quantity = row_i32(&inventory_row, "quantity")?;
            let new_quantity = i64::from(current_quantity) - i64::from(quantity);
            if new_quantity < 0 {
                return Err(ApiError::insufficient_stock(
                    "Stok tidak mencukupi untuk mengirim pesanan.",
                ));
            }
            let new_quantity = new_quantity as i32;
            tx.execute(
                "UPDATE inventory SET quantity = $2 WHERE product_id = $1::text::uuid",
                &[&product_id, &new_quantity],
            )
            .map_err(ApiError::db)?;
            let delta = -quantity;
            tx.execute(
                "INSERT INTO stock_movements
                    (product_id, delta, reason, reference_type, reference_id, created_by)
                 VALUES ($1::text::uuid, $2, 'sale', 'order', $3::text::uuid, $4::text::uuid)",
                &[&product_id, &delta, &order_id, &auth.user_id],
            )
            .map_err(ApiError::db)?;
        }
    }

    tx.execute(
        "UPDATE orders
         SET status = $3,
             payment_status = $4,
             notes = CASE WHEN $5::boolean THEN $6::text ELSE notes END,
             paid_at = CASE WHEN $7::boolean THEN now() ELSE paid_at END
         WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
        &[
            &order_id,
            &auth.store_id,
            &new_status,
            &new_payment,
            &notes_sent,
            &notes_value,
            &mark_paid,
        ],
    )
    .map_err(ApiError::db)?;

    let order = fetch_order(&mut tx, &auth.store_id, &order_id)?
        .ok_or_else(|| ApiError::internal("pesanan tidak ditemukan setelah update"))?;
    tx.commit().map_err(ApiError::db)?;
    Ok(Response::json(200, order))
}

fn allowed_status_transition(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("pending", "waiting_qc")
            | ("pending", "cancelled")
            | ("waiting_qc", "processing")
            | ("waiting_qc", "cancelled")
            | ("processing", "shipped")
            | ("processing", "cancelled")
            | ("shipped", "completed")
    )
}
