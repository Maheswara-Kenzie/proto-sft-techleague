//! Endpoint SOP QC dan inspeksi QC (delegasi ke domain qc).

use postgres::Client;
use serde_json::{Map, Value};

use crate::api::error::ApiError;
use crate::api::http::{Request, Response};
use crate::api::validate::{
    Pagination, optional_nullable_string_limited, parse_bool_query, required_bool, required_i64,
    required_string, required_trimmed_text, validate_uuid,
};
use crate::auth::AuthContext;
use crate::domain::qc::service::{
    self, CheckUpdate, NewInspection, NewSop, UpdateInspection, UpdateSop,
};
use crate::domain::qc::INSPECTION_STATUSES;

const MAX_DESCRIPTION_CHARS: usize = 2000;
const MAX_INSPECTION_NOTES_CHARS: usize = 2000;
const MAX_CHECK_NOTE_CHARS: usize = 1000;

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
    client: &mut Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let pagination = Pagination::from_request(request)?;
    let product_id = match request.query_param("productId") {
        Some(raw) => Some(validate_uuid(raw, "productId")?),
        None => None,
    };
    let is_active = parse_bool_query(request, "isActive")?;

    let body = service::list_sops(
        client,
        &auth.store_id,
        pagination.page,
        pagination.limit,
        pagination.offset,
        product_id.as_deref(),
        is_active,
    )?;
    Ok(Response::json(200, body))
}

pub fn create_sop(
    client: &mut Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let object = request.json_object()?;
    let title = required_trimmed_text(&object, "title", "Judul SOP", 1, 160)?;
    let product_id = optional_uuid_field(&object, "productId", "Produk")?;
    let description = optional_nullable_string_limited(
        &object,
        "description",
        "Deskripsi",
        MAX_DESCRIPTION_CHARS,
    )?
    .flatten();
    let items_value = object
        .get("items")
        .ok_or_else(|| ApiError::validation_field("items", "Item SOP wajib diisi."))?;
    let instructions = parse_sop_items(items_value)?;

    let detail = service::create_sop(
        client,
        &auth.store_id,
        NewSop {
            title,
            product_id,
            description,
            instructions,
        },
    )?;
    Ok(Response::json(201, detail))
}

pub fn sop_detail(
    client: &mut Client,
    auth: &AuthContext,
    raw_id: &str,
) -> Result<Response, ApiError> {
    let sop_id = validate_uuid(raw_id, "id")?;
    match service::sop_detail(client, &auth.store_id, &sop_id)? {
        Some(detail) => Ok(Response::json(200, detail)),
        None => Err(ApiError::not_found("SOP QC tidak ditemukan.")),
    }
}

pub fn update_sop(
    client: &mut Client,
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
    let product_id = if object.contains_key("productId") {
        Some(optional_uuid_field(&object, "productId", "Produk")?)
    } else {
        None
    };
    let description = optional_nullable_string_limited(
        &object,
        "description",
        "Deskripsi",
        MAX_DESCRIPTION_CHARS,
    )?;
    let is_active = if object.contains_key("isActive") {
        Some(required_bool(&object, "isActive", "isActive")?)
    } else {
        None
    };
    let instructions = match object.get("items") {
        Some(value) => Some(parse_sop_items(value)?),
        None => None,
    };

    let detail = service::update_sop(
        client,
        &auth.store_id,
        &sop_id,
        UpdateSop {
            title,
            product_id,
            description,
            is_active,
            instructions,
        },
    )?;
    Ok(Response::json(200, detail))
}

pub fn list_inspections(
    client: &mut Client,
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

    let body = service::list_inspections(
        client,
        &auth.store_id,
        pagination.page,
        pagination.limit,
        pagination.offset,
        status.as_deref(),
        product_id.as_deref(),
        order_id.as_deref(),
    )?;
    Ok(Response::json(200, body))
}

pub fn create_inspection(
    client: &mut Client,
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

    let detail = service::create_inspection(
        client,
        &auth.store_id,
        NewInspection {
            product_id,
            sop_id,
            order_id,
            order_item_id,
        },
    )?;
    Ok(Response::json(201, detail))
}

pub fn inspection_detail(
    client: &mut Client,
    auth: &AuthContext,
    raw_id: &str,
) -> Result<Response, ApiError> {
    let inspection_id = validate_uuid(raw_id, "id")?;
    match service::inspection_detail(client, &auth.store_id, &inspection_id)? {
        Some(detail) => Ok(Response::json(200, detail)),
        None => Err(ApiError::not_found("Inspeksi QC tidak ditemukan.")),
    }
}

pub fn update_inspection(
    client: &mut Client,
    auth: &AuthContext,
    raw_id: &str,
    request: &Request,
) -> Result<Response, ApiError> {
    let inspection_id = validate_uuid(raw_id, "id")?;
    let object = request.json_object()?;

    let notes = optional_nullable_string_limited(
        &object,
        "notes",
        "Catatan",
        MAX_INSPECTION_NOTES_CHARS,
    )?;

    let mut checks = Vec::new();
    if let Some(checks_value) = object.get("checks") {
        let Value::Array(checks_value) = checks_value else {
            return Err(ApiError::validation_field(
                "checks",
                "checks harus berupa array.",
            ));
        };
        for check in checks_value {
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
            let passed = required_bool(check_object, "passed", "passed")
                .map_err(|_| {
                    ApiError::validation_field(
                        "checks",
                        "Setiap check harus memiliki passed berupa boolean.",
                    )
                })?;
            let note = optional_nullable_string_limited(
                check_object,
                "note",
                "Catatan",
                MAX_CHECK_NOTE_CHARS,
            )?;
            checks.push(CheckUpdate { id, passed, note });
        }
    }
    // required_i64 dipakai oleh handler lain; jangan sampai import dianggap mati bila diubah.
    let _ = required_i64;

    let detail = service::update_inspection(
        client,
        &auth.store_id,
        &auth.user_id,
        &inspection_id,
        UpdateInspection { notes, checks },
    )?;
    Ok(Response::json(200, detail))
}

pub fn reinspect(
    client: &mut Client,
    auth: &AuthContext,
    raw_id: &str,
) -> Result<Response, ApiError> {
    let source_id = validate_uuid(raw_id, "id")?;
    let detail = service::reinspect(client, &auth.store_id, &source_id)?;
    Ok(Response::json(201, detail))
}
