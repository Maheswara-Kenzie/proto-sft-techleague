//! Endpoint SOP QC dan inspeksi QC.

use postgres::{GenericClient, Row};
use serde_json::{Map, Value, json};

use crate::api::error::ApiError;
use crate::api::handlers::AuthContext;
use crate::api::http::{Request, Response};
use crate::api::util::{row_bool, row_i32, row_i64, row_opt_bool, row_opt_string, row_string};
use crate::api::validate::{
    Pagination, optional_nullable_string, parse_bool_query, required_string, required_trimmed_text,
    validate_uuid,
};

const INSPECTION_STATUSES: [&str; 4] = ["pending", "in_progress", "passed", "failed"];

fn sop_summary_json(row: &Row) -> Result<Value, ApiError> {
    Ok(json!({
        "id": row_string(row, "id")?,
        "productId": row_opt_string(row, "product_id")?,
        "title": row_string(row, "title")?,
        "description": row_opt_string(row, "description")?,
        "isActive": row_bool(row, "is_active")?,
        "itemCount": row_i64(row, "item_count")?,
        "createdAt": row_string(row, "created_at")?,
        "updatedAt": row_string(row, "updated_at")?,
    }))
}

fn fetch_sop_detail<C: GenericClient>(
    client: &mut C,
    store_id: &str,
    sop_id: &str,
) -> Result<Option<Value>, ApiError> {
    let row = client
        .query_opt(
            "SELECT id::text AS id, product_id::text AS product_id, title, description,
                    is_active,
                    to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                    to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at
             FROM qc_sops
             WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
            &[&sop_id, &store_id],
        )
        .map_err(ApiError::db)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut object = Map::new();
    object.insert("id".to_owned(), json!(row_string(&row, "id")?));
    object.insert(
        "productId".to_owned(),
        json!(row_opt_string(&row, "product_id")?),
    );
    object.insert("title".to_owned(), json!(row_string(&row, "title")?));
    object.insert(
        "description".to_owned(),
        json!(row_opt_string(&row, "description")?),
    );
    object.insert("isActive".to_owned(), json!(row_bool(&row, "is_active")?));

    let items = client
        .query(
            "SELECT id::text AS id, position, instruction
             FROM qc_sop_items
             WHERE sop_id = $1::text::uuid
             ORDER BY position ASC",
            &[&sop_id],
        )
        .map_err(ApiError::db)?;
    let mut item_values = Vec::with_capacity(items.len());
    for item in &items {
        item_values.push(json!({
            "id": row_string(item, "id")?,
            "position": row_i32(item, "position")?,
            "instruction": row_string(item, "instruction")?,
        }));
    }
    object.insert("items".to_owned(), Value::Array(item_values));
    object.insert(
        "createdAt".to_owned(),
        json!(row_string(&row, "created_at")?),
    );
    object.insert(
        "updatedAt".to_owned(),
        json!(row_string(&row, "updated_at")?),
    );
    Ok(Some(Value::Object(object)))
}

fn parse_sop_items(items: &Value) -> Result<Vec<String>, ApiError> {
    let Value::Array(items) = items else {
        return Err(ApiError::validation_field(
            "items",
            "Item SOP harus berupa array.",
        ));
    };
    if items.is_empty() || items.len() > 50 {
        return Err(ApiError::validation_field(
            "items",
            "Item SOP harus 1–50 baris.",
        ));
    }
    let mut instructions = Vec::with_capacity(items.len());
    for item in items {
        let Value::Object(item_object) = item else {
            return Err(ApiError::validation_field(
                "items",
                "Setiap item SOP harus berupa objek.",
            ));
        };
        let instruction = required_trimmed_text(item_object, "instruction", "Instruksi", 1, 500)
            .map_err(|_| {
                ApiError::validation_field("items", "Instruksi tiap item harus 1–500 karakter.")
            })?;
        instructions.push(instruction);
    }
    Ok(instructions)
}

fn optional_uuid_field(
    object: &Map<String, Value>,
    key: &str,
    label: &str,
) -> Result<Option<String>, ApiError> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => validate_uuid(raw, key)
            .map(Some)
            .map_err(|_| ApiError::validation_field(key, format!("{label} tidak valid."))),
        Some(_) => Err(ApiError::validation_field(
            key,
            format!("{label} harus berupa teks atau null."),
        )),
    }
}

pub fn list_sops(
    client: &mut postgres::Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let pagination = Pagination::from_request(request)?;
    let product_id = match request.query_param("productId") {
        Some(raw) => Some(validate_uuid(raw, "productId")?),
        None => None,
    };
    let is_active = parse_bool_query(request, "isActive")?;

    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total
             FROM qc_sops s
             WHERE s.store_id = $1::text::uuid
               AND ($2::text::uuid IS NULL OR s.product_id = $2::text::uuid OR s.product_id IS NULL)
               AND ($3::boolean IS NULL OR s.is_active = $3::boolean)",
            &[&auth.store_id, &product_id, &is_active],
        )
        .map_err(ApiError::db)?
        .try_get("total")
        .map_err(|err| ApiError::internal(format!("kolom total: {err}")))?;

    let rows = client
        .query(
            "SELECT s.id::text AS id, s.product_id::text AS product_id, s.title, s.description,
                    s.is_active,
                    to_char(s.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                    to_char(s.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at,
                    (SELECT count(*)::bigint FROM qc_sop_items i WHERE i.sop_id = s.id) AS item_count
             FROM qc_sops s
             WHERE s.store_id = $1::text::uuid
               AND ($2::text::uuid IS NULL OR s.product_id = $2::text::uuid OR s.product_id IS NULL)
               AND ($3::boolean IS NULL OR s.is_active = $3::boolean)
             ORDER BY s.created_at DESC, s.id DESC
             LIMIT $4 OFFSET $5",
            &[
                &auth.store_id,
                &product_id,
                &is_active,
                &pagination.limit,
                &pagination.offset,
            ],
        )
        .map_err(ApiError::db)?;

    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(sop_summary_json(row)?);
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

pub fn create_sop(
    client: &mut postgres::Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let object = request.json_object()?;
    let title = required_trimmed_text(&object, "title", "Judul SOP", 1, 160)?;
    let product_id = optional_uuid_field(&object, "productId", "Produk")?;
    let description = optional_nullable_string(&object, "description", "Deskripsi")?.flatten();
    let items_value = object
        .get("items")
        .ok_or_else(|| ApiError::validation_field("items", "Item SOP wajib diisi."))?;
    let instructions = parse_sop_items(items_value)?;

    let mut tx = client.transaction().map_err(ApiError::db)?;
    if let Some(product_id) = &product_id {
        let exists = tx
            .query_opt(
                "SELECT 1 FROM products WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
                &[product_id, &auth.store_id],
            )
            .map_err(ApiError::db)?;
        if exists.is_none() {
            return Err(ApiError::not_found("Produk tidak ditemukan."));
        }
    }

    let row = tx
        .query_one(
            "INSERT INTO qc_sops (store_id, product_id, title, description)
             VALUES ($1::text::uuid, $2::text::uuid, $3, $4)
             RETURNING id::text AS id",
            &[&auth.store_id, &product_id, &title, &description],
        )
        .map_err(ApiError::db)?;
    let sop_id = row_string(&row, "id")?;
    for (index, instruction) in instructions.iter().enumerate() {
        tx.execute(
            "INSERT INTO qc_sop_items (sop_id, position, instruction)
             VALUES ($1::text::uuid, $2, $3)",
            &[&sop_id, &((index + 1) as i32), instruction],
        )
        .map_err(ApiError::db)?;
    }

    let detail = fetch_sop_detail(&mut tx, &auth.store_id, &sop_id)?
        .ok_or_else(|| ApiError::internal("SOP QC baru tidak ditemukan"))?;
    tx.commit().map_err(ApiError::db)?;
    Ok(Response::json(201, detail))
}

pub fn sop_detail(
    client: &mut postgres::Client,
    auth: &AuthContext,
    raw_id: &str,
) -> Result<Response, ApiError> {
    let sop_id = validate_uuid(raw_id, "id")?;
    match fetch_sop_detail(client, &auth.store_id, &sop_id)? {
        Some(detail) => Ok(Response::json(200, detail)),
        None => Err(ApiError::not_found("SOP QC tidak ditemukan.")),
    }
}

pub fn update_sop(
    client: &mut postgres::Client,
    auth: &AuthContext,
    raw_id: &str,
    request: &Request,
) -> Result<Response, ApiError> {
    let sop_id = validate_uuid(raw_id, "id")?;
    let object = request.json_object()?;

    let title = if object.contains_key("title") {
        Some(required_trimmed_text(
            &object,
            "title",
            "Judul SOP",
            1,
            160,
        )?)
    } else {
        None
    };
    let product_id = optional_uuid_field(&object, "productId", "Produk")?;
    let (product_sent, product_value) = match object.get("productId") {
        Some(_) => (true, product_id),
        None => (false, None),
    };
    let description = optional_nullable_string(&object, "description", "Deskripsi")?;
    let (description_sent, description_value) = match description {
        Some(value) => (true, value),
        None => (false, None),
    };
    let is_active = if object.contains_key("isActive") {
        Some(row_bool_value(&object, "isActive")?)
    } else {
        None
    };
    let instructions = match object.get("items") {
        Some(value) => Some(parse_sop_items(value)?),
        None => None,
    };

    let mut tx = client.transaction().map_err(ApiError::db)?;
    let exists = tx
        .query_opt(
            "SELECT 1 FROM qc_sops WHERE id = $1::text::uuid AND store_id = $2::text::uuid FOR UPDATE",
            &[&sop_id, &auth.store_id],
        )
        .map_err(ApiError::db)?;
    if exists.is_none() {
        return Err(ApiError::not_found("SOP QC tidak ditemukan."));
    }
    if let Some(product_id) = &product_value {
        let product_exists = tx
            .query_opt(
                "SELECT 1 FROM products WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
                &[product_id, &auth.store_id],
            )
            .map_err(ApiError::db)?;
        if product_exists.is_none() {
            return Err(ApiError::not_found("Produk tidak ditemukan."));
        }
    }

    tx.execute(
        "UPDATE qc_sops
         SET title = COALESCE($3::text, title),
             product_id = CASE WHEN $4::boolean THEN $5::text::uuid ELSE product_id END,
             description = CASE WHEN $6::boolean THEN $7::text ELSE description END,
             is_active = COALESCE($8::boolean, is_active)
         WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
        &[
            &sop_id,
            &auth.store_id,
            &title,
            &product_sent,
            &product_value,
            &description_sent,
            &description_value,
            &is_active,
        ],
    )
    .map_err(ApiError::db)?;

    if let Some(instructions) = instructions {
        tx.execute(
            "DELETE FROM qc_sop_items WHERE sop_id = $1::text::uuid",
            &[&sop_id],
        )
        .map_err(ApiError::db)?;
        for (index, instruction) in instructions.iter().enumerate() {
            tx.execute(
                "INSERT INTO qc_sop_items (sop_id, position, instruction)
                 VALUES ($1::text::uuid, $2, $3)",
                &[&sop_id, &((index + 1) as i32), instruction],
            )
            .map_err(ApiError::db)?;
        }
    }

    let detail = fetch_sop_detail(&mut tx, &auth.store_id, &sop_id)?
        .ok_or_else(|| ApiError::internal("SOP QC tidak ditemukan setelah update"))?;
    tx.commit().map_err(ApiError::db)?;
    Ok(Response::json(200, detail))
}

fn row_bool_value(object: &Map<String, Value>, key: &str) -> Result<bool, ApiError> {
    match object.get(key) {
        Some(Value::Bool(value)) => Ok(*value),
        _ => Err(ApiError::validation_field(
            key,
            format!("{key} harus berupa boolean."),
        )),
    }
}

fn inspection_summary_json(row: &Row) -> Result<Value, ApiError> {
    Ok(json!({
        "id": row_string(row, "id")?,
        "productId": row_string(row, "product_id")?,
        "productSku": row_string(row, "product_sku")?,
        "productName": row_string(row, "product_name")?,
        "sopId": row_string(row, "sop_id")?,
        "sopTitle": row_string(row, "sop_title")?,
        "orderId": row_opt_string(row, "order_id")?,
        "orderNumber": row_opt_string(row, "order_number")?,
        "previousInspectionId": row_opt_string(row, "previous_inspection_id")?,
        "status": row_string(row, "status")?,
        "createdAt": row_string(row, "created_at")?,
        "completedAt": row_opt_string(row, "completed_at")?,
    }))
}

fn fetch_inspection_detail<C: GenericClient>(
    client: &mut C,
    store_id: &str,
    inspection_id: &str,
) -> Result<Option<Value>, ApiError> {
    let row = client
        .query_opt(
            "SELECT qi.id::text AS id, qi.product_id::text AS product_id,
                    p.sku AS product_sku, p.name AS product_name,
                    qi.sop_id::text AS sop_id, s.title AS sop_title,
                    qi.order_id::text AS order_id, o.order_number,
                    qi.order_item_id::text AS order_item_id,
                    qi.previous_inspection_id::text AS previous_inspection_id,
                    qi.status, qi.notes, qi.inspected_by::text AS inspected_by,
                    to_char(qi.started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS started_at,
                    to_char(qi.completed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS completed_at,
                    to_char(qi.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                    to_char(qi.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at
             FROM qc_inspections qi
             JOIN products p ON p.id = qi.product_id
             JOIN qc_sops s ON s.id = qi.sop_id
             LEFT JOIN orders o ON o.id = qi.order_id
             WHERE qi.id = $1::text::uuid AND qi.store_id = $2::text::uuid",
            &[&inspection_id, &store_id],
        )
        .map_err(ApiError::db)?;
    let Some(row) = row else {
        return Ok(None);
    };

    let product_id = row_string(&row, "product_id")?;
    let product_sku = row_string(&row, "product_sku")?;
    let product_name = row_string(&row, "product_name")?;
    let sop_id = row_string(&row, "sop_id")?;
    let sop_title = row_string(&row, "sop_title")?;

    let checks = client
        .query(
            "SELECT id::text AS id, position, instruction, passed, note,
                    to_char(checked_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS checked_at
             FROM qc_inspection_checks
             WHERE inspection_id = $1::text::uuid
             ORDER BY position ASC",
            &[&inspection_id],
        )
        .map_err(ApiError::db)?;
    let mut check_values = Vec::with_capacity(checks.len());
    for check in &checks {
        check_values.push(json!({
            "id": row_string(check, "id")?,
            "position": row_i32(check, "position")?,
            "instruction": row_string(check, "instruction")?,
            "passed": row_opt_bool(check, "passed")?,
            "note": row_opt_string(check, "note")?,
            "checkedAt": row_opt_string(check, "checked_at")?,
        }));
    }

    Ok(Some(json!({
        "id": row_string(&row, "id")?,
        "productId": product_id,
        "product": { "id": product_id, "sku": product_sku, "name": product_name },
        "sopId": sop_id,
        "sop": { "id": sop_id, "title": sop_title },
        "orderId": row_opt_string(&row, "order_id")?,
        "orderNumber": row_opt_string(&row, "order_number")?,
        "orderItemId": row_opt_string(&row, "order_item_id")?,
        "previousInspectionId": row_opt_string(&row, "previous_inspection_id")?,
        "status": row_string(&row, "status")?,
        "notes": row_opt_string(&row, "notes")?,
        "inspectedBy": row_opt_string(&row, "inspected_by")?,
        "checks": check_values,
        "startedAt": row_opt_string(&row, "started_at")?,
        "completedAt": row_opt_string(&row, "completed_at")?,
        "createdAt": row_string(&row, "created_at")?,
        "updatedAt": row_string(&row, "updated_at")?,
    })))
}

pub fn list_inspections(
    client: &mut postgres::Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let pagination = Pagination::from_request(request)?;
    let status = match request.query_param("status") {
        Some(value) if INSPECTION_STATUSES.contains(&value) => Some(value.to_owned()),
        Some(_) => {
            return Err(ApiError::validation_field(
                "status",
                "Status inspeksi tidak valid.",
            ));
        }
        None => None,
    };
    let product_id = match request.query_param("productId") {
        Some(raw) => Some(validate_uuid(raw, "productId")?),
        None => None,
    };
    let order_id = match request.query_param("orderId") {
        Some(raw) => Some(validate_uuid(raw, "orderId")?),
        None => None,
    };
    let status_arg = status.as_deref();

    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total
             FROM qc_inspections qi
             WHERE qi.store_id = $1::text::uuid
               AND ($2::text IS NULL OR qi.status = $2::text)
               AND ($3::text::uuid IS NULL OR qi.product_id = $3::text::uuid)
               AND ($4::text::uuid IS NULL OR qi.order_id = $4::text::uuid)",
            &[&auth.store_id, &status_arg, &product_id, &order_id],
        )
        .map_err(ApiError::db)?
        .try_get("total")
        .map_err(|err| ApiError::internal(format!("kolom total: {err}")))?;

    let rows = client
        .query(
            "SELECT qi.id::text AS id, qi.product_id::text AS product_id,
                    p.sku AS product_sku, p.name AS product_name,
                    qi.sop_id::text AS sop_id, s.title AS sop_title,
                    qi.order_id::text AS order_id, o.order_number,
                    qi.previous_inspection_id::text AS previous_inspection_id,
                    qi.status,
                    to_char(qi.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                    to_char(qi.completed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS completed_at
             FROM qc_inspections qi
             JOIN products p ON p.id = qi.product_id
             JOIN qc_sops s ON s.id = qi.sop_id
             LEFT JOIN orders o ON o.id = qi.order_id
             WHERE qi.store_id = $1::text::uuid
               AND ($2::text IS NULL OR qi.status = $2::text)
               AND ($3::text::uuid IS NULL OR qi.product_id = $3::text::uuid)
               AND ($4::text::uuid IS NULL OR qi.order_id = $4::text::uuid)
             ORDER BY qi.created_at DESC, qi.id DESC
             LIMIT $5 OFFSET $6",
            &[
                &auth.store_id,
                &status_arg,
                &product_id,
                &order_id,
                &pagination.limit,
                &pagination.offset,
            ],
        )
        .map_err(ApiError::db)?;

    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(inspection_summary_json(row)?);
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

pub fn create_inspection(
    client: &mut postgres::Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let object = request.json_object()?;
    let product_id = validate_uuid(
        &required_string(&object, "productId", "Produk")?,
        "productId",
    )?;
    let sop_id = validate_uuid(&required_string(&object, "sopId", "SOP QC")?, "sopId")?;
    let order_id = optional_uuid_field(&object, "orderId", "Pesanan")?;
    let order_item_id = optional_uuid_field(&object, "orderItemId", "Item pesanan")?;
    if order_item_id.is_some() && order_id.is_none() {
        return Err(ApiError::validation_field(
            "orderItemId",
            "orderItemId memerlukan orderId.",
        ));
    }

    let mut tx = client.transaction().map_err(ApiError::db)?;
    let product_exists = tx
        .query_opt(
            "SELECT 1 FROM products WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
            &[&product_id, &auth.store_id],
        )
        .map_err(ApiError::db)?;
    if product_exists.is_none() {
        return Err(ApiError::not_found("Produk tidak ditemukan."));
    }

    let sop_row = tx
        .query_opt(
            "SELECT product_id::text AS product_id
             FROM qc_sops
             WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
            &[&sop_id, &auth.store_id],
        )
        .map_err(ApiError::db)?;
    let Some(sop_row) = sop_row else {
        return Err(ApiError::not_found("SOP QC tidak ditemukan."));
    };
    let sop_product_id = row_opt_string(&sop_row, "product_id")?;
    if let Some(sop_product_id) = sop_product_id
        && sop_product_id != product_id
    {
        return Err(ApiError::validation_field(
            "sopId",
            "SOP QC tidak berlaku untuk produk ini.",
        ));
    }

    if let Some(order_id) = &order_id {
        let order_exists = tx
            .query_opt(
                "SELECT 1 FROM orders WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
                &[order_id, &auth.store_id],
            )
            .map_err(ApiError::db)?;
        if order_exists.is_none() {
            return Err(ApiError::not_found("Pesanan tidak ditemukan."));
        }
    }
    if let (Some(order_item_id), Some(order_id)) = (&order_item_id, &order_id) {
        let item_exists = tx
            .query_opt(
                "SELECT 1
                 FROM order_items oi
                 JOIN orders o ON o.id = oi.order_id
                 WHERE oi.id = $1::text::uuid AND oi.order_id = $2::text::uuid AND o.store_id = $3::text::uuid",
                &[order_item_id, order_id, &auth.store_id],
            )
            .map_err(ApiError::db)?;
        if item_exists.is_none() {
            return Err(ApiError::validation_field(
                "orderItemId",
                "Item pesanan tidak cocok dengan pesanan.",
            ));
        }
    }

    let row = tx
        .query_one(
            "INSERT INTO qc_inspections
                (store_id, product_id, sop_id, order_id, order_item_id, status)
             VALUES ($1::text::uuid, $2::text::uuid, $3::text::uuid, $4::text::uuid, $5::text::uuid, 'pending')
             RETURNING id::text AS id",
            &[
                &auth.store_id,
                &product_id,
                &sop_id,
                &order_id,
                &order_item_id,
            ],
        )
        .map_err(ApiError::db)?;
    let inspection_id = row_string(&row, "id")?;
    tx.execute(
        "INSERT INTO qc_inspection_checks (inspection_id, sop_item_id, position, instruction)
         SELECT $1::text::uuid, id, position, instruction
         FROM qc_sop_items
         WHERE sop_id = $2::text::uuid
         ORDER BY position ASC",
        &[&inspection_id, &sop_id],
    )
    .map_err(ApiError::db)?;

    let detail = fetch_inspection_detail(&mut tx, &auth.store_id, &inspection_id)?
        .ok_or_else(|| ApiError::internal("inspeksi QC baru tidak ditemukan"))?;
    tx.commit().map_err(ApiError::db)?;
    Ok(Response::json(201, detail))
}

pub fn inspection_detail(
    client: &mut postgres::Client,
    auth: &AuthContext,
    raw_id: &str,
) -> Result<Response, ApiError> {
    let inspection_id = validate_uuid(raw_id, "id")?;
    match fetch_inspection_detail(client, &auth.store_id, &inspection_id)? {
        Some(detail) => Ok(Response::json(200, detail)),
        None => Err(ApiError::not_found("Inspeksi QC tidak ditemukan.")),
    }
}

struct CheckUpdate {
    id: String,
    passed: bool,
    note: Option<Option<String>>,
}

pub fn update_inspection(
    client: &mut postgres::Client,
    auth: &AuthContext,
    raw_id: &str,
    request: &Request,
) -> Result<Response, ApiError> {
    let inspection_id = validate_uuid(raw_id, "id")?;
    let object = request.json_object()?;

    let notes = optional_nullable_string(&object, "notes", "Catatan")?;
    let (notes_sent, notes_value) = match notes {
        Some(value) => (true, value),
        None => (false, None),
    };

    let mut check_updates = Vec::new();
    if let Some(checks_value) = object.get("checks") {
        let Value::Array(checks) = checks_value else {
            return Err(ApiError::validation_field(
                "checks",
                "checks harus berupa array.",
            ));
        };
        for check in checks {
            let Value::Object(check_object) = check else {
                return Err(ApiError::validation_field(
                    "checks",
                    "Setiap check harus berupa objek.",
                ));
            };
            let id_raw = match check_object.get("id") {
                Some(Value::String(value)) => value.clone(),
                _ => {
                    return Err(ApiError::validation_field(
                        "checks",
                        "Setiap check harus memiliki id.",
                    ));
                }
            };
            let id = validate_uuid(&id_raw, "checks")?;
            let passed = match check_object.get("passed") {
                Some(Value::Bool(value)) => *value,
                _ => {
                    return Err(ApiError::validation_field(
                        "checks",
                        "Setiap check harus memiliki passed berupa boolean.",
                    ));
                }
            };
            let note = optional_nullable_string(check_object, "note", "Catatan")?;
            check_updates.push(CheckUpdate { id, passed, note });
        }
    }

    let mut tx = client.transaction().map_err(ApiError::db)?;
    let row = tx
        .query_opt(
            "SELECT status FROM qc_inspections
             WHERE id = $1::text::uuid AND store_id = $2::text::uuid
             FOR UPDATE",
            &[&inspection_id, &auth.store_id],
        )
        .map_err(ApiError::db)?;
    let Some(row) = row else {
        return Err(ApiError::not_found("Inspeksi QC tidak ditemukan."));
    };
    let current_status = row_string(&row, "status")?;
    if current_status == "passed" || current_status == "failed" {
        return Err(ApiError::invalid_transition(
            "Inspeksi yang sudah selesai tidak dapat diubah.",
        ));
    }

    for update in &check_updates {
        let (note_sent, note_value) = match update.note {
            Some(_) => (true, update.note.clone().flatten()),
            None => (false, None),
        };
        let affected = tx
            .execute(
                "UPDATE qc_inspection_checks
                 SET passed = $3,
                     checked_at = now(),
                     note = CASE WHEN $4::boolean THEN $5::text ELSE note END
                 WHERE id = $1::text::uuid AND inspection_id = $2::text::uuid",
                &[
                    &update.id,
                    &inspection_id,
                    &update.passed,
                    &note_sent,
                    &note_value,
                ],
            )
            .map_err(ApiError::db)?;
        if affected == 0 {
            return Err(ApiError::validation_field(
                "checks",
                "Checklist tidak ditemukan pada inspeksi ini.",
            ));
        }
    }

    if notes_sent {
        tx.execute(
            "UPDATE qc_inspections SET notes = $2 WHERE id = $1::text::uuid",
            &[&inspection_id, &notes_value],
        )
        .map_err(ApiError::db)?;
    }

    let counts = tx
        .query_one(
            "SELECT count(*)::bigint AS total,
                    count(*) FILTER (WHERE passed IS NOT NULL)::bigint AS filled,
                    count(*) FILTER (WHERE passed IS FALSE)::bigint AS failed
             FROM qc_inspection_checks
             WHERE inspection_id = $1::text::uuid",
            &[&inspection_id],
        )
        .map_err(ApiError::db)?;
    let total = row_i64(&counts, "total")?;
    let filled = row_i64(&counts, "filled")?;
    let failed = row_i64(&counts, "failed")?;

    if total > 0 && filled == total {
        let new_status = if failed > 0 { "failed" } else { "passed" };
        tx.execute(
            "UPDATE qc_inspections
             SET status = $2, completed_at = now(), inspected_by = $3::text::uuid
             WHERE id = $1::text::uuid",
            &[&inspection_id, &new_status, &auth.user_id],
        )
        .map_err(ApiError::db)?;
    } else if filled > 0 {
        tx.execute(
            "UPDATE qc_inspections
             SET status = 'in_progress',
                 started_at = COALESCE(started_at, now()),
                 completed_at = NULL
             WHERE id = $1::text::uuid",
            &[&inspection_id],
        )
        .map_err(ApiError::db)?;
    } else {
        tx.execute(
            "UPDATE qc_inspections
             SET status = 'pending', completed_at = NULL
             WHERE id = $1::text::uuid",
            &[&inspection_id],
        )
        .map_err(ApiError::db)?;
    }

    let detail = fetch_inspection_detail(&mut tx, &auth.store_id, &inspection_id)?
        .ok_or_else(|| ApiError::internal("inspeksi QC tidak ditemukan setelah update"))?;
    tx.commit().map_err(ApiError::db)?;
    Ok(Response::json(200, detail))
}

pub fn reinspect(
    client: &mut postgres::Client,
    auth: &AuthContext,
    raw_id: &str,
) -> Result<Response, ApiError> {
    let source_id = validate_uuid(raw_id, "id")?;
    let mut tx = client.transaction().map_err(ApiError::db)?;
    let row = tx
        .query_opt(
            "SELECT status, product_id::text AS product_id, sop_id::text AS sop_id,
                    order_id::text AS order_id, order_item_id::text AS order_item_id
             FROM qc_inspections
             WHERE id = $1::text::uuid AND store_id = $2::text::uuid
             FOR UPDATE",
            &[&source_id, &auth.store_id],
        )
        .map_err(ApiError::db)?;
    let Some(row) = row else {
        return Err(ApiError::not_found("Inspeksi QC tidak ditemukan."));
    };
    let status = row_string(&row, "status")?;
    if status != "failed" {
        return Err(ApiError::invalid_transition(
            "Hanya inspeksi berstatus gagal yang dapat diperiksa ulang.",
        ));
    }
    let existing = tx
        .query_opt(
            "SELECT 1 FROM qc_inspections WHERE previous_inspection_id = $1::text::uuid LIMIT 1",
            &[&source_id],
        )
        .map_err(ApiError::db)?;
    if existing.is_some() {
        return Err(ApiError::conflict("Inspeksi lanjutan sudah dibuat."));
    }

    let product_id = row_string(&row, "product_id")?;
    let sop_id = row_string(&row, "sop_id")?;
    let order_id = row_opt_string(&row, "order_id")?;
    let order_item_id = row_opt_string(&row, "order_item_id")?;

    let inserted = tx
        .query_one(
            "INSERT INTO qc_inspections
                (store_id, product_id, sop_id, order_id, order_item_id,
                 previous_inspection_id, status)
             VALUES ($1::text::uuid, $2::text::uuid, $3::text::uuid, $4::text::uuid, $5::text::uuid, $6::text::uuid, 'pending')
             RETURNING id::text AS id",
            &[
                &auth.store_id,
                &product_id,
                &sop_id,
                &order_id,
                &order_item_id,
                &source_id,
            ],
        )
        .map_err(ApiError::db)?;
    let new_id = row_string(&inserted, "id")?;
    tx.execute(
        "INSERT INTO qc_inspection_checks (inspection_id, sop_item_id, position, instruction)
         SELECT $1::text::uuid, sop_item_id, position, instruction
         FROM qc_inspection_checks
         WHERE inspection_id = $2::text::uuid
         ORDER BY position ASC",
        &[&new_id, &source_id],
    )
    .map_err(ApiError::db)?;

    let detail = fetch_inspection_detail(&mut tx, &auth.store_id, &new_id)?
        .ok_or_else(|| ApiError::internal("inspeksi ulang baru tidak ditemukan"))?;
    tx.commit().map_err(ApiError::db)?;
    Ok(Response::json(201, detail))
}
