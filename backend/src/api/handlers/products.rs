//! Endpoint produk: list, buat, detail, ubah (delegasi ke domain catalog).

use postgres::Client;
use serde_json::Map;

use crate::api::error::ApiError;
use crate::api::http::{Request, Response};
use crate::api::validate::{
    Pagination, optional_nullable_string_limited, parse_bool_query, required_bool, required_i64,
    required_string, required_trimmed_text, validate_sku, validate_uuid,
};
use crate::auth::AuthContext;
use crate::domain::catalog::{self, NewProduct, UpdateProduct};

const MAX_DESCRIPTION_CHARS: usize = 2000;

pub fn list(
    client: &mut Client,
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

    let body = catalog::list_products(
        client,
        &auth.store_id,
        pagination.page,
        pagination.limit,
        pagination.offset,
        search.as_deref(),
        is_active,
    )?;
    Ok(Response::json(200, body))
}

pub fn create(
    client: &mut Client,
    auth: &AuthContext,
    request: &Request,
) -> Result<Response, ApiError> {
    let object = request.json_object()?;
    let sku = validate_sku(&required_string(&object, "sku", "SKU")?)?;
    let name = required_trimmed_text(&object, "name", "Nama produk", 1, 160)?;
    let description = optional_nullable_string_limited(
        &object,
        "description",
        "Deskripsi",
        MAX_DESCRIPTION_CHARS,
    )?
    .flatten();
    let price = required_i64(&object, "price", "Harga")?;
    let reorder_level =
        optional_i64_or_absent(&object, "reorderLevel", "Batas stok minimum")?.unwrap_or_default();
    let reorder_level = catalog::validate_reorder_level(reorder_level)?;

    let product = catalog::create_product(
        client,
        &auth.store_id,
        NewProduct {
            sku,
            name,
            description,
            price,
            reorder_level,
        },
    )?;
    Ok(Response::json(201, product))
}

pub fn detail(client: &mut Client, auth: &AuthContext, raw_id: &str) -> Result<Response, ApiError> {
    let id = validate_uuid(raw_id, "id")?;
    match catalog::product_detail(client, &auth.store_id, &id)? {
        Some(product) => Ok(Response::json(200, product)),
        None => Err(ApiError::not_found("Produk tidak ditemukan.")),
    }
}

pub fn update(
    client: &mut Client,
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
    let description = optional_nullable_string_limited(
        &object,
        "description",
        "Deskripsi",
        MAX_DESCRIPTION_CHARS,
    )?;
    let price = if object.contains_key("price") {
        Some(required_i64(&object, "price", "Harga")?)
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
        Some(catalog::validate_reorder_level(value)?)
    } else {
        None
    };

    let product = catalog::update_product(
        client,
        &auth.store_id,
        &product_id,
        UpdateProduct {
            sku,
            name,
            description,
            price,
            is_active,
            reorder_level,
        },
    )?;
    Ok(Response::json(200, product))
}

fn optional_i64_or_absent(
    object: &Map<String, serde_json::Value>,
    key: &str,
    label: &str,
) -> Result<Option<i64>, ApiError> {
    if !object.contains_key(key) || object.get(key).is_some_and(serde_json::Value::is_null) {
        return Ok(None);
    }
    Ok(Some(required_i64(object, key, label)?))
}
