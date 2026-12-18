//! Validasi input bersama (body JSON, query, UUID, pagination, batas panjang teks).

use serde_json::{Map, Value};

use crate::api::error::ApiError;
use crate::api::http::Request;

pub const MAX_PAGE: i64 = 100_000;

pub struct Pagination {
    pub page: i64,
    pub limit: i64,
    pub offset: i64,
}

impl Pagination {
    pub fn from_request(request: &Request) -> Result<Self, ApiError> {
        let page = parse_positive_query(request, "page", 1, MAX_PAGE)?;
        let limit = parse_positive_query(request, "limit", 20, 100)?;
        let offset = (page - 1)
            .checked_mul(limit)
            .ok_or_else(|| ApiError::validation_field("page", "Nilai page terlalu besar."))?;
        Ok(Self {
            page,
            limit,
            offset,
        })
    }
}

fn parse_positive_query(
    request: &Request,
    name: &str,
    default: i64,
    max: i64,
) -> Result<i64, ApiError> {
    let Some(raw) = request.query_param(name) else {
        return Ok(default);
    };
    let value = raw.parse::<i64>().map_err(|_| {
        ApiError::validation_field(name, format!("{name} harus berupa angka bulat."))
    })?;
    if value < 1 || value > max {
        let message = if max == i64::MAX {
            format!("{name} minimal 1.")
        } else {
            format!("{name} harus di antara 1 dan {max}.")
        };
        return Err(ApiError::validation_field(name, message));
    }
    Ok(value)
}

pub fn parse_bool_query(request: &Request, name: &str) -> Result<Option<bool>, ApiError> {
    let Some(raw) = request.query_param(name) else {
        return Ok(None);
    };
    match raw {
        "true" => Ok(Some(true)),
        "false" => Ok(Some(false)),
        _ => Err(ApiError::validation_field(
            name,
            format!("{name} harus true atau false."),
        )),
    }
}

pub fn validate_uuid(raw: &str, field: &str) -> Result<String, ApiError> {
    let candidate = raw.trim();
    let valid = candidate.len() == 36
        && candidate
            .bytes()
            .enumerate()
            .all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => byte == b'-',
                _ => byte.is_ascii_hexdigit(),
            });
    if !valid {
        return Err(ApiError::validation_field(field, "Format ID tidak valid."));
    }
    Ok(candidate.to_ascii_lowercase())
}

pub fn validate_sku(raw: &str) -> Result<String, ApiError> {
    let bytes = raw.as_bytes();
    let valid = (2..=40).contains(&bytes.len())
        && (bytes[0].is_ascii_uppercase() || bytes[0].is_ascii_digit())
        && bytes[1..].iter().all(|byte| {
            byte.is_ascii_uppercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        });
    if !valid {
        return Err(ApiError::validation_field(
            "sku",
            "SKU harus 2–40 karakter berupa huruf besar, angka, titik, strip, atau garis bawah.",
        ));
    }
    Ok(raw.to_owned())
}

pub fn required_string(
    object: &Map<String, Value>,
    key: &str,
    label: &str,
) -> Result<String, ApiError> {
    match object.get(key) {
        Some(Value::String(value)) => Ok(value.clone()),
        Some(Value::Null) | None => Err(ApiError::validation_field(
            key,
            format!("{label} wajib diisi."),
        )),
        Some(_) => Err(ApiError::validation_field(
            key,
            format!("{label} harus berupa teks."),
        )),
    }
}

pub fn required_trimmed_text(
    object: &Map<String, Value>,
    key: &str,
    label: &str,
    min_chars: usize,
    max_chars: usize,
) -> Result<String, ApiError> {
    let raw = required_string(object, key, label)?;
    let trimmed = raw.trim();
    let length = trimmed.chars().count();
    if length < min_chars || length > max_chars {
        return Err(ApiError::validation_field(
            key,
            format!("{label} harus {min_chars}–{max_chars} karakter."),
        ));
    }
    Ok(trimmed.to_owned())
}

/// `Ok(None)` bila key tidak ada; `Ok(Some(None))` bila null; `Ok(Some(Some(s)))` bila string.
/// Menolak teks melebihi `max_chars`.
pub fn optional_nullable_string_limited(
    object: &Map<String, Value>,
    key: &str,
    label: &str,
    max_chars: usize,
) -> Result<Option<Option<String>>, ApiError> {
    match object.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) => {
            if value.chars().count() > max_chars {
                return Err(ApiError::validation_field(
                    key,
                    format!("{label} maksimal {max_chars} karakter."),
                ));
            }
            Ok(Some(Some(value.clone())))
        }
        Some(_) => Err(ApiError::validation_field(
            key,
            format!("{label} harus berupa teks atau null."),
        )),
    }
}

pub fn required_i64(object: &Map<String, Value>, key: &str, label: &str) -> Result<i64, ApiError> {
    match object.get(key) {
        Some(Value::Number(number)) => number.as_i64().ok_or_else(|| {
            ApiError::validation_field(key, format!("{label} harus berupa bilangan bulat."))
        }),
        Some(Value::Null) | None => Err(ApiError::validation_field(
            key,
            format!("{label} wajib diisi."),
        )),
        Some(_) => Err(ApiError::validation_field(
            key,
            format!("{label} harus berupa bilangan bulat."),
        )),
    }
}

pub fn required_bool(
    object: &Map<String, Value>,
    key: &str,
    label: &str,
) -> Result<bool, ApiError> {
    match object.get(key) {
        Some(Value::Bool(value)) => Ok(*value),
        Some(Value::Null) | None => Err(ApiError::validation_field(
            key,
            format!("{label} wajib diisi."),
        )),
        Some(_) => Err(ApiError::validation_field(
            key,
            format!("{label} harus berupa boolean."),
        )),
    }
}

pub fn validate_email(raw: &str) -> Result<String, ApiError> {
    let email = raw.trim();
    let valid = (3..=254).contains(&email.len())
        && !email.chars().any(char::is_whitespace)
        && match email.split_once('@') {
            Some((local, domain)) => {
                !local.is_empty()
                    && !domain.is_empty()
                    && !domain.contains('@')
                    && !domain.starts_with('.')
                    && !domain.ends_with('.')
                    && domain.contains('.')
            }
            None => false,
        };
    if !valid {
        return Err(ApiError::validation_field(
            "email",
            "Format email tidak valid.",
        ));
    }
    Ok(email.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(query: &[(&str, &str)]) -> Request {
        Request {
            method: "GET".to_owned(),
            path: "/api/v1/test".to_owned(),
            query: query
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            headers: std::collections::HashMap::new(),
            body: Vec::new(),
            client_ip: None,
        }
    }

    fn object(value: Value) -> Map<String, Value> {
        match value {
            Value::Object(map) => map,
            _ => panic!("objek"),
        }
    }

    #[test]
    fn validates_email() {
        assert_eq!(
            validate_email(" Toko@Contoh.ID ").expect("email valid"),
            "Toko@Contoh.ID"
        );
        assert!(validate_email("bukan-email").is_err());
        assert!(validate_email("@contoh.id").is_err());
        assert!(validate_email("a@contoh").is_err());
        assert!(validate_email("a b@contoh.id").is_err());
    }

    #[test]
    fn validates_sku_and_uuid() {
        assert_eq!(validate_sku("TSK-001").expect("sku valid"), "TSK-001");
        assert!(validate_sku("a").is_err());
        assert!(validate_sku("tsk001").is_err());
        assert!(validate_sku("TSK 001").is_err());
        let uuid = "123e4567-e89b-12d3-a456-426614174000";
        assert_eq!(validate_uuid(uuid, "id").expect("uuid"), uuid);
        assert!(validate_uuid("bukan-uuid", "id").is_err());
        assert!(validate_uuid("123e4567e89b12d3a456426614174000", "id").is_err());
    }

    #[test]
    fn validates_pagination_and_query_bool() {
        let default = Pagination::from_request(&request(&[])).expect("default");
        assert_eq!((default.page, default.limit, default.offset), (1, 20, 0));
        let custom = Pagination::from_request(&request(&[("page", "3"), ("limit", "50")]))
            .expect("custom");
        assert_eq!((custom.page, custom.limit, custom.offset), (3, 50, 100));
        assert!(Pagination::from_request(&request(&[("page", "0")])).is_err());
        assert!(Pagination::from_request(&request(&[("limit", "101")])).is_err());
        assert!(Pagination::from_request(&request(&[("page", "100001")])).is_err());
        assert_eq!(
            parse_bool_query(&request(&[("lowStock", "true")]), "lowStock").expect("bool"),
            Some(true)
        );
        assert!(parse_bool_query(&request(&[("lowStock", "1")]), "lowStock").is_err());
    }

    #[test]
    fn validates_required_and_optional_fields() {
        let obj = object(serde_json::json!({
            "name": "  Produk  ",
            "description": null,
            "price": 100,
            "flag": true,
        }));
        assert_eq!(
            required_trimmed_text(&obj, "name", "Nama", 1, 10).expect("nama"),
            "Produk"
        );
        assert_eq!(
            optional_nullable_string_limited(&obj, "description", "Deskripsi", 100).expect("desc"),
            Some(None)
        );
        assert_eq!(required_i64(&obj, "price", "Harga").expect("harga"), 100);
        assert!(required_bool(&obj, "flag", "Flag").expect("flag"));
        assert!(required_i64(&obj, "missing", "Harga").is_err());
    }

    #[test]
    fn enforces_optional_text_max_length() {
        let long = "x".repeat(11);
        let obj = object(serde_json::json!({ "notes": long }));
        assert!(optional_nullable_string_limited(&obj, "notes", "Catatan", 10).is_err());
        let ok = object(serde_json::json!({ "notes": "sepuluh___" }));
        assert!(optional_nullable_string_limited(&ok, "notes", "Catatan", 10).is_ok());
    }
}
