//! Endpoint inventori: daftar stok, penyesuaian stok, riwayat pergerakan.

use postgres::Client;

use crate::api::error::ApiError;
use crate::api::http::{Request, Response};
use crate::api::validate::{
    Pagination, optional_nullable_string_limited, parse_bool_query, required_i64,
    required_string, validate_uuid,
};
use crate::auth::AuthContext;
use crate::domain::inventory::{self, MovementInput};

const MAX_NOTE_CHARS: usize = 1000;

pub fn list_inventory(
    client: &mut Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let pagination = Pagination::from_request(request)?;
    let low_stock = parse_bool_query(request, "lowStock")?;
    let is_active = parse_bool_query(request, "isActive")?;

    let body = inventory::list_inventory(
        client,
        &auth.store_id,
        pagination.page,
        pagination.limit,
        pagination.offset,
        low_stock,
        is_active,
    )?;
    Ok(Response::json(200, body))
}

pub fn create_movement(
    client: &mut Client,
    auth: &AuthContext,
    raw_product_id: &str,
    request: &Request,
) -> Result<Response, ApiError> {
    let product_id = validate_uuid(raw_product_id, "productId")?;
    let object = request.json_object()?;
    let delta_raw = required_i64(&object, "delta", "Delta stok")?;
    let delta = inventory::validate_delta(delta_raw)?;
    let reason = required_string(&object, "reason", "Alasan")?;
    let note = optional_nullable_string_limited(&object, "note", "Catatan", MAX_NOTE_CHARS)?
        .flatten();

    let body = inventory::create_movement(
        client,
        &auth.store_id,
        &auth.user_id,
        &product_id,
        MovementInput {
            delta,
            reason,
            note,
        },
    )?;
    Ok(Response::json(201, body))
}

pub fn list_movements(
    client: &mut Client,
    auth: &AuthContext,
    raw_product_id: &str,
    request: &Request,
) -> Result<Response, ApiError> {
    let product_id = validate_uuid(raw_product_id, "productId")?;
    let pagination = Pagination::from_request(request)?;

    let body = inventory::list_movements(
        client,
        &auth.store_id,
        &product_id,
        pagination.page,
        pagination.limit,
        pagination.offset,
    )?;
    Ok(Response::json(200, body))
}
