//! Util parsing/penulisan HTTP minimal di atas `std::net` (tanpa framework).

use std::collections::HashMap;
use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde::Deserialize;
use serde::de::{self, MapAccess, Visitor};
use serde_json::{Map, Value};

use crate::api::error::ApiError;

pub const MAX_BODY_BYTES: usize = 1024 * 1024;
pub const MAX_HEADER_BYTES: usize = 32 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone)]
pub struct RequestHead {
    pub method: String,
    pub path: String,
    pub raw_query: String,
    pub headers: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    pub client_ip: Option<String>,
}

struct UniqueJsonObject(Map<String, Value>);

impl<'de> Deserialize<'de> for UniqueJsonObject {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct UniqueObjectVisitor;

        impl<'de> Visitor<'de> for UniqueObjectVisitor {
            type Value = UniqueJsonObject;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("objek JSON tanpa key duplikat")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut map = Map::new();
                while let Some(key) = access.next_key::<String>()? {
                    if map.contains_key(&key) {
                        return Err(de::Error::custom("key-duplikat"));
                    }
                    let value = access.next_value::<Value>()?;
                    map.insert(key, value);
                }
                Ok(UniqueJsonObject(map))
            }
        }

        deserializer.deserialize_map(UniqueObjectVisitor)
    }
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }

    pub fn query_param(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// Parse body sebagai objek JSON; key duplikat ditolak.
    pub fn json_object(&self) -> Result<Map<String, Value>, ApiError> {
        let first = self
            .body
            .iter()
            .find(|byte| !byte.is_ascii_whitespace())
            .copied();
        if first != Some(b'{') {
            return Err(ApiError::validation(
                if first == Some(b'[') {
                    "Body harus berupa objek JSON."
                } else {
                    "Body harus berupa JSON yang valid."
                },
            ));
        }
        let parsed: UniqueJsonObject = serde_json::from_slice(&self.body).map_err(|err| {
            if err.to_string().contains("key-duplikat") {
                ApiError::validation("Body JSON tidak boleh memiliki key duplikat.")
            } else {
                ApiError::validation("Body harus berupa JSON yang valid.")
            }
        })?;
        Ok(parsed.0)
    }
}

#[derive(Debug)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn json<T: serde::Serialize>(status: u16, value: T) -> Self {
        match serde_json::to_vec(&value) {
            Ok(body) => Self {
                status,
                headers: vec![(
                    "Content-Type".to_owned(),
                    "application/json; charset=utf-8".to_owned(),
                )],
                body,
            },
            // Serialisasi response gagal tidak boleh mengirim status sukses dengan body error.
            Err(_) => Self {
                status: 500,
                headers: vec![(
                    "Content-Type".to_owned(),
                    "application/json; charset=utf-8".to_owned(),
                )],
                body: b"{\"error\":{\"code\":\"INTERNAL_ERROR\",\"message\":\"Terjadi kesalahan pada server.\"}}"
                    .to_vec(),
            },
        }
    }

    pub fn empty(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }
}

/// Baca request line + header. `Ok(None)` bila koneksi ditutup tanpa data.
pub fn read_head(reader: &mut BufReader<TcpStream>) -> Result<Option<RequestHead>, ApiError> {
    let mut budget = MAX_HEADER_BYTES;
    let Some(request_line) = read_line(reader, &mut budget)? else {
        return Ok(None);
    };
    if request_line.is_empty() {
        return Err(ApiError::validation("Format request HTTP tidak valid."));
    }
    let request_line = std::str::from_utf8(&request_line)
        .map_err(|_| ApiError::validation("Format request HTTP tidak valid."))?;
    let mut parts = request_line.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(ApiError::validation("Format request HTTP tidak valid."));
    };
    if version != "HTTP/1.1" && version != "HTTP/1.0" {
        return Err(ApiError::validation("Versi HTTP tidak didukung."));
    }
    if method.is_empty() || !method.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(ApiError::validation("Method HTTP tidak valid."));
    }
    if !target.starts_with('/') {
        return Err(ApiError::validation("Target request tidak valid."));
    }

    let mut headers = HashMap::new();
    loop {
        let Some(line) = read_line(reader, &mut budget)? else {
            return Err(ApiError::validation("Header request tidak lengkap."));
        };
        if line.is_empty() {
            break;
        }
        let line = std::str::from_utf8(&line)
            .map_err(|_| ApiError::validation("Header request tidak valid."))?;
        let Some((name, value)) = line.split_once(':') else {
            return Err(ApiError::validation("Header request tidak valid."));
        };
        let name = name.trim().to_ascii_lowercase();
        if name.is_empty() {
            return Err(ApiError::validation("Header request tidak valid."));
        }
        headers.insert(name, value.trim().to_owned());
    }

    let (path, raw_query) = match target.split_once('?') {
        Some((path, query)) => (path.to_owned(), query.to_owned()),
        None => (target.to_owned(), String::new()),
    };
    Ok(Some(RequestHead {
        method: method.to_owned(),
        path,
        raw_query,
        headers,
    }))
}

/// Baca body sesuai `Content-Length` dengan batas 1 MB dan validasi Content-Type.
pub fn read_body(
    reader: &mut BufReader<TcpStream>,
    head: RequestHead,
    client_ip: Option<String>,
) -> Result<Request, ApiError> {
    if let Some(encoding) = head.headers.get("transfer-encoding")
        && !encoding.eq_ignore_ascii_case("identity")
    {
        return Err(ApiError::validation("Transfer-Encoding tidak didukung."));
    }

    let content_length = match head.headers.get("content-length") {
        Some(raw) => raw
            .trim()
            .parse::<usize>()
            .map_err(|_| ApiError::validation("Content-Length tidak valid."))?,
        None => 0,
    };
    if content_length > MAX_BODY_BYTES {
        return Err(ApiError::payload_too_large());
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|_| ApiError::validation("Body request tidak lengkap."))?;
        let is_json = head
            .headers
            .get("content-type")
            .map(|value| {
                value
                    .split(';')
                    .next()
                    .map(str::trim)
                    .is_some_and(|media| media.eq_ignore_ascii_case("application/json"))
            })
            .unwrap_or(false);
        if !is_json {
            return Err(ApiError::unsupported_media_type());
        }
    }

    let query = parse_query(&head.raw_query)?;
    Ok(Request {
        method: head.method,
        path: head.path,
        query,
        headers: head.headers,
        body,
        client_ip,
    })
}

fn read_line(
    reader: &mut BufReader<TcpStream>,
    budget: &mut usize,
) -> Result<Option<Vec<u8>>, ApiError> {
    if *budget == 0 {
        return Err(ApiError::validation("Header request terlalu besar."));
    }
    let mut line = Vec::new();
    let limit = (*budget) as u64;
    let read = reader
        .by_ref()
        .take(limit)
        .read_until(b'\n', &mut line)
        .map_err(|_| ApiError::validation("Gagal membaca request."))?;
    *budget -= read;
    if read == 0 {
        return Ok(None);
    }
    if !line.ends_with(b"\n") {
        if *budget == 0 {
            return Err(ApiError::validation("Header request terlalu besar."));
        }
        return Err(ApiError::validation("Format request HTTP tidak valid."));
    }
    line.pop();
    if line.ends_with(b"\r") {
        line.pop();
    }
    Ok(Some(line))
}

fn parse_query(raw: &str) -> Result<Vec<(String, String)>, ApiError> {
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let mut pairs = Vec::new();
    for part in raw.split('&') {
        if part.is_empty() {
            continue;
        }
        let (key, value) = match part.split_once('=') {
            Some((key, value)) => (decode_component(key)?, decode_component(value)?),
            None => (decode_component(part)?, String::new()),
        };
        pairs.push((key, value));
    }
    Ok(pairs)
}

fn decode_component(raw: &str) -> Result<String, ApiError> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' => {
                if index + 2 >= bytes.len() {
                    return Err(ApiError::validation("Query string tidak valid."));
                }
                let hi = hex_value(bytes[index + 1]);
                let lo = hex_value(bytes[index + 2]);
                let (Some(hi), Some(lo)) = (hi, lo) else {
                    return Err(ApiError::validation("Query string tidak valid."));
                };
                out.push((hi << 4) | lo);
                index += 3;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| ApiError::validation("Query string tidak valid."))
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub fn configure_stream(stream: &TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    Ok(())
}

pub fn write_response(
    stream: &mut TcpStream,
    response: &Response,
    cors_origin: Option<&str>,
) -> std::io::Result<()> {
    let mut head = String::new();
    head.push_str(&format!(
        "HTTP/1.1 {} {}\r\n",
        response.status,
        reason_phrase(response.status)
    ));
    for (name, value) in &response.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if let Some(origin) = cors_origin {
        head.push_str(&format!("Access-Control-Allow-Origin: {origin}\r\n"));
        head.push_str("Vary: Origin\r\n");
    }
    head.push_str("X-Content-Type-Options: nosniff\r\n");
    head.push_str("X-Frame-Options: DENY\r\n");
    head.push_str("Referrer-Policy: no-referrer\r\n");
    head.push_str("Connection: close\r\n");
    head.push_str(&format!("Content-Length: {}\r\n", response.body.len()));
    head.push_str("\r\n");

    stream.write_all(head.as_bytes())?;
    if !response.body.is_empty() {
        stream.write_all(&response.body)?;
    }
    stream.flush()
}

pub fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Entity",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Unknown",
    }
}
