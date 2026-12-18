//! JWT HS256 (header/payload base64url + HMAC-SHA256) dan hash token sesi.

use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::AuthError;

const ISSUER: &str = "techleague-api";
const MIN_SECRET_BYTES: usize = 32;
const MAX_FUTURE_CLOCK_SKEW_SECS: i64 = 60;

type HmacSha256 = Hmac<Sha256>;

/// Layanan penandatanganan/verifikasi JWT. Secret tidak pernah dilog.
#[derive(Clone)]
pub struct JwtService {
    secret: Vec<u8>,
    ttl_secs: i64,
    issuer: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JwtClaims {
    pub sub: String,
    pub store_id: String,
    pub jti: String,
    pub iat: i64,
    pub exp: i64,
    pub iss: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedToken {
    pub token: String,
    pub jti: String,
    pub expires_at: i64,
}

impl JwtService {
    pub fn new(secret: impl Into<Vec<u8>>, ttl_secs: u64) -> Result<Self, AuthError> {
        let secret = secret.into();
        if secret.len() < MIN_SECRET_BYTES || secret.iter().all(u8::is_ascii_whitespace) {
            return Err(AuthError::InvalidSecret);
        }
        let ttl_secs = i64::try_from(ttl_secs).map_err(|_| AuthError::InvalidClaims)?;
        if ttl_secs <= 0 {
            return Err(AuthError::InvalidClaims);
        }
        Ok(Self {
            secret,
            ttl_secs,
            issuer: ISSUER.to_owned(),
        })
    }

    /// Secret acak per-instance; dipakai konstruktor test/local tanpa env JWT_SECRET.
    pub fn ephemeral(ttl_secs: u64) -> Result<Self, AuthError> {
        let mut secret = [0u8; MIN_SECRET_BYTES];
        getrandom::fill(&mut secret).map_err(AuthError::Random)?;
        Self::new(secret.to_vec(), ttl_secs)
    }

    pub fn ttl_secs(&self) -> i64 {
        self.ttl_secs
    }

    pub fn issue(&self, user_id: &str, store_id: &str) -> Result<IssuedToken, AuthError> {
        self.issue_at(user_id, store_id, unix_now())
    }

    pub fn issue_at(
        &self,
        user_id: &str,
        store_id: &str,
        now_unix: i64,
    ) -> Result<IssuedToken, AuthError> {
        if user_id.is_empty() || store_id.is_empty() {
            return Err(AuthError::InvalidClaims);
        }
        let jti = generate_jti()?;
        let exp = now_unix
            .checked_add(self.ttl_secs)
            .ok_or(AuthError::InvalidClaims)?;
        let header = json!({ "alg": "HS256", "typ": "JWT" });
        let payload = json!({
            "iss": self.issuer,
            "sub": user_id,
            "store_id": store_id,
            "jti": jti,
            "iat": now_unix,
            "exp": exp,
        });
        let header_part = URL_SAFE_NO_PAD.encode(
            serde_json::to_vec(&header).map_err(|_| AuthError::Signing)?,
        );
        let payload_part = URL_SAFE_NO_PAD.encode(
            serde_json::to_vec(&payload).map_err(|_| AuthError::Signing)?,
        );
        let signing_input = format!("{header_part}.{payload_part}");
        let signature = self.sign(signing_input.as_bytes())?;
        let signature_part = URL_SAFE_NO_PAD.encode(signature);
        Ok(IssuedToken {
            token: format!("{signing_input}.{signature_part}"),
            jti,
            expires_at: exp,
        })
    }

    pub fn verify(&self, token: &str) -> Result<JwtClaims, AuthError> {
        self.verify_at(token, unix_now())
    }

    pub fn verify_at(&self, token: &str, now_unix: i64) -> Result<JwtClaims, AuthError> {
        let mut parts = token.split('.');
        let (Some(header_part), Some(payload_part), Some(signature_part), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(AuthError::MalformedToken);
        };
        if header_part.is_empty() || payload_part.is_empty() || signature_part.is_empty() {
            return Err(AuthError::MalformedToken);
        }

        let header_bytes = URL_SAFE_NO_PAD
            .decode(header_part)
            .map_err(|_| AuthError::MalformedToken)?;
        let header: Value =
            serde_json::from_slice(&header_bytes).map_err(|_| AuthError::MalformedToken)?;
        if header.get("alg").and_then(Value::as_str) != Some("HS256")
            || header.get("typ").and_then(Value::as_str) != Some("JWT")
        {
            return Err(AuthError::InvalidClaims);
        }

        let signature = URL_SAFE_NO_PAD
            .decode(signature_part)
            .map_err(|_| AuthError::MalformedToken)?;
        let signing_input = format!("{header_part}.{payload_part}");
        let mut mac =
            HmacSha256::new_from_slice(&self.secret).map_err(|_| AuthError::Signing)?;
        mac.update(signing_input.as_bytes());
        mac.verify_slice(&signature)
            .map_err(|_| AuthError::InvalidSignature)?;

        let payload_bytes = URL_SAFE_NO_PAD
            .decode(payload_part)
            .map_err(|_| AuthError::MalformedToken)?;
        let payload: Value =
            serde_json::from_slice(&payload_bytes).map_err(|_| AuthError::MalformedToken)?;
        let sub = payload
            .get("sub")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or(AuthError::InvalidClaims)?
            .to_owned();
        let store_id = payload
            .get("store_id")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or(AuthError::InvalidClaims)?
            .to_owned();
        let jti = payload
            .get("jti")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or(AuthError::InvalidClaims)?
            .to_owned();
        let iat = payload
            .get("iat")
            .and_then(Value::as_i64)
            .ok_or(AuthError::InvalidClaims)?;
        let exp = payload
            .get("exp")
            .and_then(Value::as_i64)
            .ok_or(AuthError::InvalidClaims)?;
        let iss = payload
            .get("iss")
            .and_then(Value::as_str)
            .ok_or(AuthError::InvalidClaims)?
            .to_owned();

        if iss != self.issuer || exp <= iat || iat > now_unix + MAX_FUTURE_CLOCK_SKEW_SECS {
            return Err(AuthError::InvalidClaims);
        }
        if exp <= now_unix {
            return Err(AuthError::TokenExpired);
        }
        Ok(JwtClaims {
            sub,
            store_id,
            jti,
            iat,
            exp,
            iss,
        })
    }

    fn sign(&self, input: &[u8]) -> Result<Vec<u8>, AuthError> {
        let mut mac =
            HmacSha256::new_from_slice(&self.secret).map_err(|_| AuthError::Signing)?;
        mac.update(input);
        Ok(mac.finalize().into_bytes().to_vec())
    }
}

pub fn unix_now() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_secs() as i64,
        Err(_) => 0,
    }
}

/// Hash token JWT dengan SHA-256 (hex) untuk lookup/revocation di `user_sessions.token_hash`.
pub fn hash_session_token(token: &str) -> String {
    hex_lower(&Sha256::digest(token.as_bytes()))
}

fn generate_jti() -> Result<String, AuthError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(AuthError::Random)?;
    Ok(hex_lower(&bytes))
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"0123456789abcdef0123456789abcdef";

    fn service() -> JwtService {
        JwtService::new(SECRET.to_vec(), 3600).expect("service valid")
    }

    #[test]
    fn short_secret_rejected() {
        assert!(matches!(
            JwtService::new(b"pendek".to_vec(), 3600),
            Err(AuthError::InvalidSecret)
        ));
    }

    #[test]
    fn issues_and_verifies_token() {
        let service = service();
        let issued = service
            .issue_at("user-1", "store-1", 1_000)
            .expect("issue token");
        assert_eq!(issued.expires_at, 4_600);
        assert_eq!(issued.token.split('.').count(), 3);

        let claims = service.verify_at(&issued.token, 1_001).expect("verify");
        assert_eq!(claims.sub, "user-1");
        assert_eq!(claims.store_id, "store-1");
        assert_eq!(claims.jti, issued.jti);
        assert_eq!(claims.iat, 1_000);
        assert_eq!(claims.exp, 4_600);
        assert_eq!(claims.iss, ISSUER);
    }

    #[test]
    fn rejects_tampered_payload_and_signature() {
        let service = service();
        let issued = service
            .issue_at("user-1", "store-1", 1_000)
            .expect("issue token");
        let parts: Vec<&str> = issued.token.split('.').collect();

        let forged_payload = URL_SAFE_NO_PAD.encode(
            serde_json::to_vec(&json!({
                "iss": ISSUER,
                "sub": "user-lain",
                "store_id": "store-lain",
                "jti": issued.jti,
                "iat": 1_000,
                "exp": 4_600,
            }))
            .expect("json"),
        );
        let tampered = format!("{}.{}.{}", parts[0], forged_payload, parts[2]);
        assert!(matches!(
            service.verify_at(&tampered, 1_001),
            Err(AuthError::InvalidSignature)
        ));

        let mut bad_sig = issued.token.clone();
        bad_sig.push('x');
        assert!(service.verify_at(&bad_sig, 1_001).is_err());
    }

    #[test]
    fn rejects_expired_token() {
        let service = service();
        let issued = service
            .issue_at("user-1", "store-1", 1_000)
            .expect("issue token");
        assert!(matches!(
            service.verify_at(&issued.token, 4_600),
            Err(AuthError::TokenExpired)
        ));
    }

    #[test]
    fn rejects_wrong_secret_and_alg_none() {
        let service = service();
        let other = JwtService::new(b"abcdefabcdefabcdefabcdefabcdefab".to_vec(), 3600)
            .expect("service lain");
        let issued = service
            .issue_at("user-1", "store-1", 1_000)
            .expect("issue token");
        assert!(matches!(
            other.verify_at(&issued.token, 1_001),
            Err(AuthError::InvalidSignature)
        ));

        let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"none","typ":"JWT"}"#);
        let payload = URL_SAFE_NO_PAD.encode(br#"{"iss":"techleague-api","sub":"u","store_id":"s","jti":"j","iat":1,"exp":9999999999}"#);
        let none_token = format!("{header}.{payload}.");
        assert!(matches!(
            service.verify_at(&none_token, 1),
            Err(AuthError::MalformedToken)
        ));
        let none_token_sig = format!("{header}.{payload}.AAAA");
        assert!(matches!(
            service.verify_at(&none_token_sig, 1),
            Err(AuthError::InvalidClaims)
        ));
    }

    #[test]
    fn rejects_malformed_tokens() {
        let service = service();
        assert!(matches!(
            service.verify_at("bukan.token", 1),
            Err(AuthError::MalformedToken)
        ));
        assert!(matches!(
            service.verify_at("a.b.c.d", 1),
            Err(AuthError::MalformedToken)
        ));
    }

    #[test]
    fn session_token_hash_is_deterministic() {
        let token = "token-contoh";
        let hash = hash_session_token(token);
        assert_eq!(hash.len(), 64);
        assert_eq!(hash, hash_session_token(token));
        assert_ne!(hash, hash_session_token("token-lain"));
        assert_ne!(hash, token);
    }

    #[test]
    fn ephemeral_service_generates_tokens() {
        let service = JwtService::ephemeral(60).expect("ephemeral");
        let issued = service.issue("u", "s").expect("issue");
        assert!(service.verify(&issued.token).is_ok());
    }
}
