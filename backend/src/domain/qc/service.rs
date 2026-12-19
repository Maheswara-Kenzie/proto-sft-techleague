//! Service SOP QC dan inspeksi QC.

use std::collections::HashSet;

use postgres::{Client, GenericClient, Row};
use serde_json::{Map, Value, json};

use crate::domain::DomainError;
use crate::domain::qc::state::{can_reinspect, can_update_inspection, derive_inspection_status};
use crate::domain::repository::{
    row_bool, row_i32, row_i64, row_opt_bool, row_opt_string, row_string,
};

pub struct NewSop {
    pub title: String,
    pub product_id: Option<String>,
    pub description: Option<String>,
    pub instructions: Vec<String>,
}

pub struct UpdateSop {
    pub title: Option<String>,
    pub product_id: Option<Option<String>>,
    pub description: Option<Option<String>>,
    pub is_active: Option<bool>,
    pub instructions: Option<Vec<String>>,
}

pub struct NewInspection {
    pub product_id: String,
    pub sop_id: String,
    pub order_id: Option<String>,
    pub order_item_id: Option<String>,
}

pub struct CheckUpdate {
    pub id: String,
    pub passed: bool,
    pub note: Option<Option<String>>,
}

pub struct UpdateInspection {
    pub notes: Option<Option<String>>,
    pub checks: Vec<CheckUpdate>,
}

fn sop_summary_json(row: &Row) -> Result<Value, DomainError> {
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
) -> Result<Option<Value>, DomainError> {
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
        .map_err(DomainError::from)?;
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
        .map_err(DomainError::from)?;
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

pub fn list_sops(
    client: &mut Client,
    store_id: &str,
    page: i64,
    limit: i64,
    offset: i64,
    product_id: Option<&str>,
    is_active: Option<bool>,
) -> Result<Value, DomainError> {
    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total
             FROM qc_sops s
             WHERE s.store_id = $1::text::uuid
               AND ($2::text::uuid IS NULL OR s.product_id = $2::text::uuid OR s.product_id IS NULL)
               AND ($3::boolean IS NULL OR s.is_active = $3::boolean)",
            &[&store_id, &product_id, &is_active],
        )
        .map_err(DomainError::from)?
        .try_get("total")
        .map_err(|err| DomainError::internal(format!("kolom total: {err}")))?;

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
            &[&store_id, &product_id, &is_active, &limit, &offset],
        )
        .map_err(DomainError::from)?;

    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(sop_summary_json(row)?);
    }
    Ok(json!({
        "data": data,
        "meta": { "page": page, "limit": limit, "total": total }
    }))
}

pub fn create_sop(
    client: &mut Client,
    store_id: &str,
    input: NewSop,
) -> Result<Value, DomainError> {
    let mut tx = client.transaction().map_err(DomainError::from)?;
    if let Some(product_id) = &input.product_id {
        let exists = tx
            .query_opt(
                "SELECT 1 FROM products WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
                &[product_id, &store_id],
            )
            .map_err(DomainError::from)?;
        if exists.is_none() {
            return Err(DomainError::not_found("Produk tidak ditemukan."));
        }
    }
    let row = tx
        .query_one(
            "INSERT INTO qc_sops (store_id, product_id, title, description)
             VALUES ($1::text::uuid, $2::text::uuid, $3, $4)
             RETURNING id::text AS id",
            &[
                &store_id,
                &input.product_id,
                &input.title,
                &input.description,
            ],
        )
        .map_err(DomainError::from)?;
    let sop_id = row_string(&row, "id")?;
    for (index, instruction) in input.instructions.iter().enumerate() {
        tx.execute(
            "INSERT INTO qc_sop_items (sop_id, position, instruction)
             VALUES ($1::text::uuid, $2, $3)",
            &[&sop_id, &((index + 1) as i32), instruction],
        )
        .map_err(DomainError::from)?;
    }
    let detail = fetch_sop_detail(&mut tx, store_id, &sop_id)?
        .ok_or_else(|| DomainError::internal("SOP QC baru tidak ditemukan"))?;
    tx.commit().map_err(DomainError::from)?;
    Ok(detail)
}

pub fn sop_detail(
    client: &mut Client,
    store_id: &str,
    sop_id: &str,
) -> Result<Option<Value>, DomainError> {
    fetch_sop_detail(client, store_id, sop_id)
}

pub fn update_sop(
    client: &mut Client,
    store_id: &str,
    sop_id: &str,
    input: UpdateSop,
) -> Result<Value, DomainError> {
    let (product_sent, product_value) = match input.product_id {
        Some(value) => (true, value),
        None => (false, None),
    };
    let (description_sent, description_value) = match input.description {
        Some(value) => (true, value),
        None => (false, None),
    };
    let mut tx = client.transaction().map_err(DomainError::from)?;
    let exists = tx
        .query_opt(
            "SELECT 1 FROM qc_sops WHERE id = $1::text::uuid AND store_id = $2::text::uuid FOR UPDATE",
            &[&sop_id, &store_id],
        )
        .map_err(DomainError::from)?;
    if exists.is_none() {
        return Err(DomainError::not_found("SOP QC tidak ditemukan."));
    }
    if let Some(product_id) = &product_value {
        let product_exists = tx
            .query_opt(
                "SELECT 1 FROM products WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
                &[product_id, &store_id],
            )
            .map_err(DomainError::from)?;
        if product_exists.is_none() {
            return Err(DomainError::not_found("Produk tidak ditemukan."));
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
            &store_id,
            &input.title,
            &product_sent,
            &product_value,
            &description_sent,
            &description_value,
            &input.is_active,
        ],
    )
    .map_err(DomainError::from)?;

    if let Some(instructions) = input.instructions {
        tx.execute(
            "DELETE FROM qc_sop_items WHERE sop_id = $1::text::uuid",
            &[&sop_id],
        )
        .map_err(DomainError::from)?;
        for (index, instruction) in instructions.iter().enumerate() {
            tx.execute(
                "INSERT INTO qc_sop_items (sop_id, position, instruction)
                 VALUES ($1::text::uuid, $2, $3)",
                &[&sop_id, &((index + 1) as i32), instruction],
            )
            .map_err(DomainError::from)?;
        }
    }
    let detail = fetch_sop_detail(&mut tx, store_id, sop_id)?
        .ok_or_else(|| DomainError::internal("SOP QC tidak ditemukan setelah update"))?;
    tx.commit().map_err(DomainError::from)?;
    Ok(detail)
}

fn inspection_summary_json(row: &Row) -> Result<Value, DomainError> {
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
) -> Result<Option<Value>, DomainError> {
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
        .map_err(DomainError::from)?;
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
        .map_err(DomainError::from)?;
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
    client: &mut Client,
    store_id: &str,
    page: i64,
    limit: i64,
    offset: i64,
    status: Option<&str>,
    product_id: Option<&str>,
    order_id: Option<&str>,
) -> Result<Value, DomainError> {
    let total: i64 = client
        .query_one(
            "SELECT count(*)::bigint AS total
             FROM qc_inspections qi
             WHERE qi.store_id = $1::text::uuid
               AND ($2::text IS NULL OR qi.status = $2::text)
               AND ($3::text::uuid IS NULL OR qi.product_id = $3::text::uuid)
               AND ($4::text::uuid IS NULL OR qi.order_id = $4::text::uuid)",
            &[&store_id, &status, &product_id, &order_id],
        )
        .map_err(DomainError::from)?
        .try_get("total")
        .map_err(|err| DomainError::internal(format!("kolom total: {err}")))?;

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
                &store_id,
                &status,
                &product_id,
                &order_id,
                &limit,
                &offset,
            ],
        )
        .map_err(DomainError::from)?;

    let mut data = Vec::with_capacity(rows.len());
    for row in &rows {
        data.push(inspection_summary_json(row)?);
    }
    Ok(json!({
        "data": data,
        "meta": { "page": page, "limit": limit, "total": total }
    }))
}

pub fn create_inspection(
    client: &mut Client,
    store_id: &str,
    input: NewInspection,
) -> Result<Value, DomainError> {
    if input.order_item_id.is_some() && input.order_id.is_none() {
        return Err(DomainError::validation_field(
            "orderItemId",
            "orderItemId memerlukan orderId.",
        ));
    }
    let mut tx = client.transaction().map_err(DomainError::from)?;
    let product_exists = tx
        .query_opt(
            "SELECT 1 FROM products WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
            &[&input.product_id, &store_id],
        )
        .map_err(DomainError::from)?;
    if product_exists.is_none() {
        return Err(DomainError::not_found("Produk tidak ditemukan."));
    }
    let sop_row = tx
        .query_opt(
            "SELECT product_id::text AS product_id
             FROM qc_sops
             WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
            &[&input.sop_id, &store_id],
        )
        .map_err(DomainError::from)?;
    let Some(sop_row) = sop_row else {
        return Err(DomainError::not_found("SOP QC tidak ditemukan."));
    };
    let sop_product_id = row_opt_string(&sop_row, "product_id")?;
    if let Some(sop_product_id) = sop_product_id
        && sop_product_id != input.product_id
    {
        return Err(DomainError::validation_field(
            "sopId",
            "SOP QC tidak berlaku untuk produk ini.",
        ));
    }
    if let Some(order_id) = &input.order_id {
        let order_exists = tx
            .query_opt(
                "SELECT 1 FROM orders WHERE id = $1::text::uuid AND store_id = $2::text::uuid",
                &[order_id, &store_id],
            )
            .map_err(DomainError::from)?;
        if order_exists.is_none() {
            return Err(DomainError::not_found("Pesanan tidak ditemukan."));
        }
    }
    if let (Some(order_item_id), Some(order_id)) = (&input.order_item_id, &input.order_id) {
        let item_row = tx
            .query_opt(
                "SELECT oi.product_id::text AS product_id
                 FROM order_items oi
                 JOIN orders o ON o.id = oi.order_id
                 WHERE oi.id = $1::text::uuid
                   AND oi.order_id = $2::text::uuid
                   AND o.store_id = $3::text::uuid",
                &[order_item_id, order_id, &store_id],
            )
            .map_err(DomainError::from)?;
        let Some(item_row) = item_row else {
            return Err(DomainError::validation_field(
                "orderItemId",
                "Item pesanan tidak cocok dengan pesanan.",
            ));
        };
        let item_product_id = row_string(&item_row, "product_id")?;
        if item_product_id != input.product_id {
            return Err(DomainError::validation_field(
                "orderItemId",
                "Item pesanan tidak sesuai dengan produk inspeksi.",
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
                &store_id,
                &input.product_id,
                &input.sop_id,
                &input.order_id,
                &input.order_item_id,
            ],
        )
        .map_err(DomainError::from)?;
    let inspection_id = row_string(&row, "id")?;
    tx.execute(
        "INSERT INTO qc_inspection_checks (inspection_id, sop_item_id, position, instruction)
         SELECT $1::text::uuid, id, position, instruction
         FROM qc_sop_items
         WHERE sop_id = $2::text::uuid
         ORDER BY position ASC",
        &[&inspection_id, &input.sop_id],
    )
    .map_err(DomainError::from)?;
    let detail = fetch_inspection_detail(&mut tx, store_id, &inspection_id)?
        .ok_or_else(|| DomainError::internal("inspeksi QC baru tidak ditemukan"))?;
    tx.commit().map_err(DomainError::from)?;
    Ok(detail)
}

pub fn inspection_detail(
    client: &mut Client,
    store_id: &str,
    inspection_id: &str,
) -> Result<Option<Value>, DomainError> {
    fetch_inspection_detail(client, store_id, inspection_id)
}

pub fn update_inspection(
    client: &mut Client,
    store_id: &str,
    user_id: &str,
    inspection_id: &str,
    input: UpdateInspection,
) -> Result<Value, DomainError> {
    let (notes_sent, notes_value) = match input.notes {
        Some(value) => (true, value),
        None => (false, None),
    };
    let mut seen = HashSet::with_capacity(input.checks.len());
    for check in &input.checks {
        if !seen.insert(check.id.as_str()) {
            return Err(DomainError::validation_field(
                "checks",
                "Checklist duplikat dalam satu permintaan.",
            ));
        }
    }

    let mut tx = client.transaction().map_err(DomainError::from)?;
    let row = tx
        .query_opt(
            "SELECT status FROM qc_inspections
             WHERE id = $1::text::uuid AND store_id = $2::text::uuid
             FOR UPDATE",
            &[&inspection_id, &store_id],
        )
        .map_err(DomainError::from)?;
    let Some(row) = row else {
        return Err(DomainError::not_found("Inspeksi QC tidak ditemukan."));
    };
    let current_status = row_string(&row, "status")?;
    if !can_update_inspection(&current_status) {
        return Err(DomainError::invalid_transition(
            "Inspeksi yang sudah selesai tidak dapat diubah.",
        ));
    }

    for update in &input.checks {
        let (note_sent, note_value) = match &update.note {
            Some(note) => (true, note.clone()),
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
            .map_err(DomainError::from)?;
        if affected == 0 {
            return Err(DomainError::validation_field(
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
        .map_err(DomainError::from)?;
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
        .map_err(DomainError::from)?;
    let total = row_i64(&counts, "total")?;
    let filled = row_i64(&counts, "filled")?;
    let failed = row_i64(&counts, "failed")?;
    let new_status = derive_inspection_status(total, filled, failed);

    match new_status {
        "passed" | "failed" => {
            tx.execute(
                "UPDATE qc_inspections
                 SET status = $2, completed_at = now(), inspected_by = $3::text::uuid
                 WHERE id = $1::text::uuid",
                &[&inspection_id, &new_status, &user_id],
            )
            .map_err(DomainError::from)?;
        }
        "in_progress" => {
            tx.execute(
                "UPDATE qc_inspections
                 SET status = 'in_progress',
                     started_at = COALESCE(started_at, now()),
                     completed_at = NULL
                 WHERE id = $1::text::uuid",
                &[&inspection_id],
            )
            .map_err(DomainError::from)?;
        }
        _ => {
            tx.execute(
                "UPDATE qc_inspections
                 SET status = 'pending', completed_at = NULL
                 WHERE id = $1::text::uuid",
                &[&inspection_id],
            )
            .map_err(DomainError::from)?;
        }
    }

    let detail = fetch_inspection_detail(&mut tx, store_id, inspection_id)?
        .ok_or_else(|| DomainError::internal("inspeksi QC tidak ditemukan setelah update"))?;
    tx.commit().map_err(DomainError::from)?;
    Ok(detail)
}

pub fn reinspect(
    client: &mut Client,
    store_id: &str,
    source_id: &str,
) -> Result<Value, DomainError> {
    let mut tx = client.transaction().map_err(DomainError::from)?;
    let row = tx
        .query_opt(
            "SELECT status, product_id::text AS product_id, sop_id::text AS sop_id,
                    order_id::text AS order_id, order_item_id::text AS order_item_id
             FROM qc_inspections
             WHERE id = $1::text::uuid AND store_id = $2::text::uuid
             FOR UPDATE",
            &[&source_id, &store_id],
        )
        .map_err(DomainError::from)?;
    let Some(row) = row else {
        return Err(DomainError::not_found("Inspeksi QC tidak ditemukan."));
    };
    let status = row_string(&row, "status")?;
    if !can_reinspect(&status) {
        return Err(DomainError::invalid_transition(
            "Hanya inspeksi berstatus gagal yang dapat diperiksa ulang.",
        ));
    }
    let existing = tx
        .query_opt(
            "SELECT 1 FROM qc_inspections WHERE previous_inspection_id = $1::text::uuid LIMIT 1",
            &[&source_id],
        )
        .map_err(DomainError::from)?;
    if existing.is_some() {
        return Err(DomainError::conflict("Inspeksi lanjutan sudah dibuat."));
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
                &store_id,
                &product_id,
                &sop_id,
                &order_id,
                &order_item_id,
                &source_id,
            ],
        )
        .map_err(DomainError::from)?;
    let new_id = row_string(&inserted, "id")?;
    tx.execute(
        "INSERT INTO qc_inspection_checks (inspection_id, sop_item_id, position, instruction)
         SELECT $1::text::uuid, sop_item_id, position, instruction
         FROM qc_inspection_checks
         WHERE inspection_id = $2::text::uuid
         ORDER BY position ASC",
        &[&new_id, &source_id],
    )
    .map_err(DomainError::from)?;
    let detail = fetch_inspection_detail(&mut tx, store_id, &new_id)?
        .ok_or_else(|| DomainError::internal("inspeksi ulang baru tidak ditemukan"))?;
    tx.commit().map_err(DomainError::from)?;
    Ok(detail)
}
