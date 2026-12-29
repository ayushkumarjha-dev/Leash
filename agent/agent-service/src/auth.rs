//! Signed request verification matching Android Keystore ECDSA P-256 (`SHA256withECDSA`).
//!
//! Every request except `/health` and `POST /pair` must include:
//! - `X-Device-Id`: paired device identifier
//! - `X-Timestamp`: UNIX epoch seconds (must be within ±60 s of server clock)
//! - `X-Nonce`: unique request ID (single-use for replay protection)
//! - `X-Signature`: base64 DER-encoded ECDSA P-256 signature over:
//!   `"{METHOD}\n{PATH}\n{TIMESTAMP}\n{NONCE}\n{BODY_SHA256_HEX}"`

use crate::store::Store;
use base64::Engine;
use chrono::Utc;
use p256::ecdsa::{signature::Verifier, DerSignature, VerifyingKey};
use p256::pkcs8::DecodePublicKey;
use sha2::{Digest, Sha256};

pub const MAX_CLOCK_SKEW_SECS: i64 = 60;

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("missing required authentication header: {0}")]
    MissingHeader(&'static str),
    #[error("invalid timestamp format")]
    InvalidTimestamp,
    #[error("timestamp outside allowed clock skew window")]
    ExpiredTimestamp,
    #[error("authentication failed")]
    UnknownDevice,
    #[error("authentication failed")]
    RevokedDevice,
    #[error("invalid public key encoding")]
    InvalidPublicKey,
    #[error("invalid signature encoding")]
    InvalidSignatureEncoding,
    #[error("signature verification failed")]
    BadSignature,
    #[error("replayed request nonce")]
    ReplayedNonce,
    #[error("internal store error")]
    Internal,
}

impl AuthError {
    pub fn code(&self) -> &'static str {
        match self {
            AuthError::MissingHeader(_) => "AUTH_MISSING_HEADER",
            AuthError::InvalidTimestamp => "AUTH_INVALID_TIMESTAMP",
            AuthError::ExpiredTimestamp => "AUTH_EXPIRED_TIMESTAMP",
            // Unified code avoids device-existence / revocation state oracle (SEC-41).
            AuthError::UnknownDevice | AuthError::RevokedDevice | AuthError::BadSignature => {
                "AUTH_BAD_SIGNATURE"
            }
            AuthError::InvalidPublicKey => "AUTH_INVALID_KEY",
            AuthError::InvalidSignatureEncoding => "AUTH_INVALID_SIG",
            AuthError::ReplayedNonce => "AUTH_REPLAY",
            AuthError::Internal => "INTERNAL_ERROR",
        }
    }
}

pub fn canonical_payload(
    method: &str,
    path: &str,
    timestamp: &str,
    nonce: &str,
    body: &[u8],
) -> Vec<u8> {
    let body_hash = hex::encode(Sha256::digest(body));
    format!(
        "{}\n{}\n{}\n{}\n{}",
        method.to_ascii_uppercase(),
        path,
        timestamp,
        nonce,
        body_hash
    )
    .into_bytes()
}

/// Validates required authentication headers are present before buffering request bodies (`SEC-22`).
pub fn check_required_headers(headers: &axum::http::HeaderMap) -> Result<(), AuthError> {
    let _ = get_header(headers, "x-device-id")?;
    let _ = get_header(headers, "x-timestamp")?;
    let _ = get_header(headers, "x-nonce")?;
    let _ = get_header(headers, "x-signature")?;
    Ok(())
}

/// Overflow-safe timestamp skew check (`SEC-41`: avoids `(now - ts).abs()` panic on `i64::MIN`).
pub fn is_timestamp_fresh(now: i64, ts: i64) -> bool {
    now.abs_diff(ts) <= MAX_CLOCK_SKEW_SECS as u64
}

pub fn verify_request(
    store: &Store,
    method: &str,
    path: &str,
    headers: &axum::http::HeaderMap,
    body: &[u8],
) -> Result<String, AuthError> {
    let device_id = get_header(headers, "x-device-id")?;
    let timestamp_str = get_header(headers, "x-timestamp")?;
    let nonce = get_header(headers, "x-nonce")?;
    let sig_b64 = get_header(headers, "x-signature")?;

    if device_id.len() > 128 || nonce.len() > 128 || sig_b64.len() > 256 {
        return Err(AuthError::InvalidSignatureEncoding);
    }

    let ts: i64 = timestamp_str
        .parse()
        .map_err(|_| AuthError::InvalidTimestamp)?;
    let now = Utc::now().timestamp();
    if !is_timestamp_fresh(now, ts) {
        return Err(AuthError::ExpiredTimestamp);
    }

    let device = store
        .get_device(device_id)
        .map_err(|_| AuthError::Internal)?
        .ok_or(AuthError::UnknownDevice)?;
    if device.revoked {
        return Err(AuthError::RevokedDevice);
    }

    let key_der = base64::engine::general_purpose::STANDARD
        .decode(device.public_key_spki_b64.trim())
        .map_err(|_| AuthError::InvalidPublicKey)?;
    let verifying_key =
        VerifyingKey::from_public_key_der(&key_der).map_err(|_| AuthError::InvalidPublicKey)?;

    let sig_der = base64::engine::general_purpose::STANDARD
        .decode(sig_b64.trim())
        .map_err(|_| AuthError::InvalidSignatureEncoding)?;
    let signature =
        DerSignature::from_bytes(&sig_der).map_err(|_| AuthError::InvalidSignatureEncoding)?;

    let payload = canonical_payload(method, path, timestamp_str, nonce, body);
    verifying_key
        .verify(&payload, &signature)
        .map_err(|_| AuthError::BadSignature)?;

    // Record nonce only after signature verifies so attackers cannot poison valid nonces.
    let is_fresh = store.record_nonce(nonce).map_err(|_| AuthError::Internal)?;
    if !is_fresh {
        return Err(AuthError::ReplayedNonce);
    }

    let _ = store.touch_device(device_id);
    Ok(device_id.to_string())
}

fn get_header<'a>(
    headers: &'a axum::http::HeaderMap,
    name: &'static str,
) -> Result<&'a str, AuthError> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.trim().is_empty())
        .ok_or(AuthError::MissingHeader(name))
}
