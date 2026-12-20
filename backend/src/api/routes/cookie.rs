//! Cookie refresh session `scm_refresh` (HttpOnly, SameSite=Lax).

use axum::http::HeaderMap;
use axum::http::header::{COOKIE, HeaderValue};

pub const REFRESH_COOKIE_NAME: &str = "scm_refresh";
const REFRESH_COOKIE_PATH: &str = "/api/v1/auth";

/// Baca token refresh dari header `Cookie`; nilai pertama yang cocok dipakai.
pub fn read(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let Some((name, value)) = part.trim().split_once('=') else {
            continue;
        };
        if name.trim() == REFRESH_COOKIE_NAME && !value.is_empty() {
            return Some(value.trim().to_owned());
        }
    }
    None
}

/// `Set-Cookie` untuk refresh token; `Secure` hanya dipasang bila dikonfigurasi.
pub fn set(token: &str, max_age_secs: i64, secure: bool) -> Option<HeaderValue> {
    let mut value = format!(
        "{REFRESH_COOKIE_NAME}={token}; HttpOnly; Path={REFRESH_COOKIE_PATH}; SameSite=Lax; Max-Age={max_age_secs}"
    );
    if secure {
        value.push_str("; Secure");
    }
    HeaderValue::from_str(&value).ok()
}

/// `Set-Cookie` kedaluwarsa untuk menghapus cookie di browser.
pub fn clear(secure: bool) -> Option<HeaderValue> {
    let mut value = format!(
        "{REFRESH_COOKIE_NAME}=; HttpOnly; Path={REFRESH_COOKIE_PATH}; SameSite=Lax; Max-Age=0"
    );
    if secure {
        value.push_str("; Secure");
    }
    HeaderValue::from_str(&value).ok()
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;
    use axum::http::header::COOKIE;

    use super::*;

    #[test]
    fn reads_named_cookie_among_others() {
        let mut headers = HeaderMap::new();
        headers.insert(
            COOKIE,
            HeaderValue::from_static("a=1; scm_refresh=abc123; b=2"),
        );
        assert_eq!(read(&headers).as_deref(), Some("abc123"));

        let empty = HeaderMap::new();
        assert_eq!(read(&empty), None);

        let mut other = HeaderMap::new();
        other.insert(COOKIE, HeaderValue::from_static("lain=1; scm_refresh="));
        assert_eq!(read(&other), None);
    }

    #[test]
    fn set_cookie_flags_and_secure_toggle() {
        let plain = set("token", 3600, false).expect("header valid");
        let text = plain.to_str().expect("ascii");
        assert!(text.starts_with("scm_refresh=token;"));
        assert!(text.contains("HttpOnly"));
        assert!(text.contains("Path=/api/v1/auth"));
        assert!(text.contains("SameSite=Lax"));
        assert!(text.contains("Max-Age=3600"));
        assert!(!text.contains("Secure"));

        let secure = set("token", 3600, true).expect("header valid");
        assert!(secure.to_str().expect("ascii").contains("; Secure"));

        let cleared = clear(false).expect("header valid");
        let cleared_text = cleared.to_str().expect("ascii");
        assert!(cleared_text.starts_with("scm_refresh=;"));
        assert!(cleared_text.contains("Max-Age=0"));
    }
}
