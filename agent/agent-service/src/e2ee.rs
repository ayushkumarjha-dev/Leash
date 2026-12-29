//! Application-layer End-to-End Encryption (E2EE v1) over the Cloudflare relay.
//!
//! Protocol contract (matches `android` client):
//! - Laptop holds a persistent P-256 ECDH keypair (`e2ee.key`, DPAPI-protected) and a
//!   random 32-byte `telemetry_key`.
//! - QR code carries `&ek=<b64url_nopad_spki_p256>`.
//! - `POST /pair` returns `"telemetry_key": "<b64url_nopad_32B>"`.
//! - Relay HTTP requests carry `X-Leash-E2EE: v1` and `X-Leash-E2EE-Eph: <b64url_nopad_spki>`.
//!   - `Z = ECDH(e2ee_priv, eph_pub)` (32-byte raw big-endian X coordinate).
//!   - `prk = HMAC-SHA256(key=b"leash-e2ee-v1", msg=Z)`
//!   - `req_key = HMAC-SHA256(prk, b"req\x01")`
//!   - `resp_key = HMAC-SHA256(prk, b"resp\x01")`
//!   - Request body envelope: `{"iv":"<b64url_12B>","ct":"<b64url_ct_tag>"}`
//!     with AES-256-GCM AAD = `"req\n{METHOD}\n{PATH}"` (path without query string).
//!   - Response body envelope: `{"iv":"<b64url_12B>","ct":"<b64url_ct_tag>"}`
//!     with AES-256-GCM AAD = `"resp\n{METHOD}\n{PATH}\n{STATUS}"` and header `X-Leash-E2EE: v1`.
//! - Relay WebSocket telemetry frame envelope:
//!   `{"e2ee":"v1","iv":"<b64url_12B>","ct":"<b64url_ct_tag>"}`
//!   with AES-256-GCM(telemetry_key, iv, aad=b"telemetry\nv1").

use crate::win_security;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{Context, Result};
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use hmac::{Hmac, Mac};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::pkcs8::{DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey};
use p256::{PublicKey, SecretKey};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use zeroize::Zeroizing;

pub const E2EE_VERSION: &str = "v1";
pub const HEADER_E2EE: &str = "x-leash-e2ee";
pub const HEADER_E2EE_EPH: &str = "x-leash-e2ee-eph";
const E2EE_ENTROPY: &[u8] = b"Leash-E2EE-Key-v1";
const HKDF_SALT: &[u8] = b"leash-e2ee-v1";
const MAX_SPKI_B64_LEN: usize = 256;
const TELEMETRY_AAD: &[u8] = b"telemetry\nv1";

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Serialize, Deserialize)]
struct PersistedE2eeFile {
    private_pkcs8_b64: String,
    #[serde(default)]
    telemetry_key_b64url: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct E2eeEnvelope {
    pub iv: String,
    pub ct: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TelemetryE2eeEnvelope {
    pub e2ee: String,
    pub iv: String,
    pub ct: String,
}

pub struct SessionKeys {
    pub req_key: Zeroizing<[u8; 32]>,
    pub resp_key: Zeroizing<[u8; 32]>,
}

#[derive(Clone)]
pub struct E2eeIdentity {
    secret: Arc<SecretKey>,
    public_spki_b64url: String,
    telemetry_key: Arc<RwLock<Zeroizing<[u8; 32]>>>,
    file_path: Option<PathBuf>,
}

impl E2eeIdentity {
    /// Loads existing DPAPI-protected `e2ee.key` or creates a new persistent P-256 ECDH keypair
    /// and 32-byte `telemetry_key`. Fails closed on corruption (never overwrites corrupt key).
    pub fn load_or_create(data_dir: &Path) -> Result<Self> {
        let path = data_dir.join("e2ee.key");
        if path.exists() {
            let (plain, was_legacy) = win_security::read_protected_secret(&path, E2EE_ENTROPY)
                .context("failed to read e2ee.key (fail-closed)")?;
            let mut parsed: PersistedE2eeFile =
                serde_json::from_slice(&plain).context("corrupt e2ee.key JSON (fail-closed)")?;
            let pkcs8 = Zeroizing::new(
                STANDARD
                    .decode(parsed.private_pkcs8_b64.trim())
                    .context("invalid base64 private key in e2ee.key")?,
            );
            parsed.private_pkcs8_b64 = String::new();
            let secret = SecretKey::from_pkcs8_der(&pkcs8)
                .map_err(|_| anyhow::anyhow!("invalid P-256 PKCS#8 key in e2ee.key"))?;
            let public_spki_b64url = encode_spki_b64url(&secret.public_key())?;

            let mut need_persist = was_legacy;
            let telemetry_key = if parsed.telemetry_key_b64url.trim().is_empty() {
                need_persist = true;
                generate_telemetry_key()
            } else {
                let raw = Zeroizing::new(
                    URL_SAFE_NO_PAD
                        .decode(parsed.telemetry_key_b64url.trim())
                        .context("invalid telemetry_key in e2ee.key")?,
                );
                if raw.len() != 32 {
                    anyhow::bail!("corrupt telemetry_key length in e2ee.key");
                }
                let mut arr = Zeroizing::new([0u8; 32]);
                arr.copy_from_slice(&raw);
                arr
            };

            let id = Self {
                secret: Arc::new(secret),
                public_spki_b64url,
                telemetry_key: Arc::new(RwLock::new(telemetry_key)),
                file_path: Some(path),
            };
            if need_persist {
                id.persist()?;
            }
            return Ok(id);
        }

        let secret = SecretKey::random(&mut rand::thread_rng());
        let public_spki_b64url = encode_spki_b64url(&secret.public_key())?;
        let telemetry_key = generate_telemetry_key();
        let id = Self {
            secret: Arc::new(secret),
            public_spki_b64url,
            telemetry_key: Arc::new(RwLock::new(telemetry_key)),
            file_path: Some(path),
        };
        id.persist()?;
        Ok(id)
    }

    #[cfg(test)]
    pub fn ephemeral_for_test() -> Self {
        let secret = SecretKey::random(&mut rand::thread_rng());
        let public_spki_b64url = encode_spki_b64url(&secret.public_key()).expect("spki");
        Self {
            secret: Arc::new(secret),
            public_spki_b64url,
            telemetry_key: Arc::new(RwLock::new(generate_telemetry_key())),
            file_path: None,
        }
    }

    pub fn public_key_b64url(&self) -> &str {
        &self.public_spki_b64url
    }

    pub fn telemetry_key_b64url(&self) -> Zeroizing<String> {
        let guard = self
            .telemetry_key
            .read()
            .unwrap_or_else(|e| e.into_inner());
        Zeroizing::new(URL_SAFE_NO_PAD.encode(&guard[..]))
    }

    /// Generates and persists a fresh 32-byte telemetry key (used on unpair/revocation).
    pub fn rotate_telemetry_key(&self) -> Result<()> {
        {
            let mut guard = self
                .telemetry_key
                .write()
                .map_err(|_| anyhow::anyhow!("telemetry key lock poisoned"))?;
            *guard = generate_telemetry_key();
        }
        if self.file_path.is_some() {
            self.persist()?;
        }
        Ok(())
    }

    fn persist(&self) -> Result<()> {
        let Some(path) = &self.file_path else {
            return Ok(());
        };
        let pkcs8 = self
            .secret
            .to_pkcs8_der()
            .map_err(|_| anyhow::anyhow!("failed to export E2EE private key"))?;
        let priv_b64 = Zeroizing::new(STANDARD.encode(pkcs8.as_bytes()));
        let tkey_b64 = self.telemetry_key_b64url();
        let file = PersistedE2eeFile {
            private_pkcs8_b64: priv_b64.to_string(),
            telemetry_key_b64url: tkey_b64.to_string(),
        };
        let json = Zeroizing::new(serde_json::to_vec(&file)?);
        win_security::write_protected_secret(path, &json, E2EE_ENTROPY)
    }

    /// Derives request/response AES-256-GCM keys from the caller's ephemeral P-256 SPKI key.
    pub fn derive_session_keys(&self, eph_spki_b64url: &str) -> Result<SessionKeys> {
        let trimmed = eph_spki_b64url.trim();
        if trimmed.is_empty() || trimmed.len() > MAX_SPKI_B64_LEN {
            anyhow::bail!("invalid ephemeral public key length");
        }
        let eph_der = URL_SAFE_NO_PAD
            .decode(trimmed)
            .context("ephemeral public key is not valid base64url")?;
        let eph_pub = PublicKey::from_public_key_der(&eph_der)
            .map_err(|_| anyhow::anyhow!("ephemeral key is not a valid P-256 SPKI key"))?;
        derive_keys_from_pair(&self.secret, &eph_pub)
    }

    /// Decrypts an incoming E2EE v1 request body (empty body stays empty).
    pub fn decrypt_request(
        &self,
        keys: &SessionKeys,
        method: &str,
        path: &str,
        raw_body: &[u8],
    ) -> Result<Vec<u8>> {
        if raw_body.is_empty() {
            return Ok(Vec::new());
        }
        let env: E2eeEnvelope =
            serde_json::from_slice(raw_body).context("invalid E2EE request JSON envelope")?;
        let aad = format!("req\n{}\n{}", method.to_ascii_uppercase(), path);
        decrypt_envelope(&keys.req_key, &env, aad.as_bytes())
    }

    /// Encrypts an outgoing E2EE v1 response body with a fresh random 12-byte IV.
    pub fn encrypt_response(
        &self,
        keys: &SessionKeys,
        method: &str,
        path: &str,
        status: u16,
        plain_body: &[u8],
    ) -> Result<Vec<u8>> {
        let aad = format!("resp\n{}\n{}\n{}", method.to_ascii_uppercase(), path, status);
        let env = encrypt_envelope(&keys.resp_key, plain_body, aad.as_bytes())?;
        Ok(serde_json::to_vec(&env)?)
    }

    /// Encrypts a telemetry JSON string for relay WebSocket transport.
    pub fn encrypt_telemetry(&self, plaintext_json: &str) -> Result<String> {
        let key = self
            .telemetry_key
            .read()
            .map_err(|_| anyhow::anyhow!("telemetry key lock poisoned"))?;
        let env = encrypt_envelope(&key, plaintext_json.as_bytes(), TELEMETRY_AAD)?;
        Ok(serde_json::to_string(&TelemetryE2eeEnvelope {
            e2ee: E2EE_VERSION.to_string(),
            iv: env.iv,
            ct: env.ct,
        })?)
    }
}

fn generate_telemetry_key() -> Zeroizing<[u8; 32]> {
    let mut k = Zeroizing::new([0u8; 32]);
    rand::thread_rng().fill_bytes(&mut k[..]);
    k
}

fn encode_spki_b64url(pub_key: &PublicKey) -> Result<String> {
    let spki = pub_key
        .to_public_key_der()
        .map_err(|_| anyhow::anyhow!("failed to encode P-256 public key DER"))?;
    Ok(URL_SAFE_NO_PAD.encode(spki.as_bytes()))
}

pub fn derive_keys_from_pair(priv_key: &SecretKey, peer_pub: &PublicKey) -> Result<SessionKeys> {
    let shared_point = (peer_pub.to_projective() * *priv_key.to_nonzero_scalar()).to_affine();
    let encoded = shared_point.to_encoded_point(false);
    let x = encoded
        .x()
        .ok_or_else(|| anyhow::anyhow!("ECDH shared point is identity"))?;
    let mut z = Zeroizing::new([0u8; 32]);
    z.copy_from_slice(x.as_slice());

    let prk = hmac_sha256(HKDF_SALT, &z[..]);
    let req_key = hmac_sha256(&prk[..], b"req\x01");
    let resp_key = hmac_sha256(&prk[..], b"resp\x01");
    Ok(SessionKeys { req_key, resp_key })
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(msg);
    let out = mac.finalize().into_bytes();
    let mut arr = Zeroizing::new([0u8; 32]);
    arr.copy_from_slice(&out);
    arr
}

pub fn encrypt_envelope(key: &[u8; 32], plaintext: &[u8], aad: &[u8]) -> Result<E2eeEnvelope> {
    let cipher = Aes256Gcm::new_from_slice(key).expect("valid 32-byte key");
    let mut iv = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut iv);
    let nonce = Nonce::from_slice(&iv);
    let ct = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| anyhow::anyhow!("E2EE AES-256-GCM encryption failed"))?;
    Ok(E2eeEnvelope {
        iv: URL_SAFE_NO_PAD.encode(iv),
        ct: URL_SAFE_NO_PAD.encode(ct),
    })
}

pub fn decrypt_envelope(key: &[u8; 32], env: &E2eeEnvelope, aad: &[u8]) -> Result<Vec<u8>> {
    let iv = URL_SAFE_NO_PAD
        .decode(env.iv.trim())
        .context("invalid E2EE IV base64url")?;
    if iv.len() != 12 {
        anyhow::bail!("E2EE IV must be 12 bytes");
    }
    let ct = URL_SAFE_NO_PAD
        .decode(env.ct.trim())
        .context("invalid E2EE ciphertext base64url")?;
    if ct.len() < 16 {
        anyhow::bail!("E2EE ciphertext truncated");
    }
    let cipher = Aes256Gcm::new_from_slice(key).expect("valid 32-byte key");
    cipher
        .decrypt(
            Nonce::from_slice(&iv),
            Payload { msg: &ct, aad },
        )
        .map_err(|_| anyhow::anyhow!("E2EE decryption/authentication failed"))
}

#[cfg(test)]
pub fn decrypt_telemetry_for_test(tkey_b64url: &str, envelope_json: &str) -> Result<String> {
    let raw = URL_SAFE_NO_PAD.decode(tkey_b64url)?;
    let mut key = [0u8; 32];
    key.copy_from_slice(&raw);
    let env: TelemetryE2eeEnvelope = serde_json::from_str(envelope_json)?;
    assert_eq!(env.e2ee, E2EE_VERSION);
    let plain = decrypt_envelope(&key, &E2eeEnvelope { iv: env.iv, ct: env.ct }, TELEMETRY_AAD)?;
    Ok(String::from_utf8(plain)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn e2ee_roundtrip_matches_client_and_server_and_rejects_tamper() {
        let server = E2eeIdentity::ephemeral_for_test();
        let server_pub = PublicKey::from_public_key_der(
            &URL_SAFE_NO_PAD.decode(server.public_key_b64url()).unwrap(),
        )
        .unwrap();

        // Client side
        let eph_priv = SecretKey::random(&mut rand::thread_rng());
        let eph_pub_b64 = encode_spki_b64url(&eph_priv.public_key()).unwrap();
        let client_keys = derive_keys_from_pair(&eph_priv, &server_pub).unwrap();
        let req_env = encrypt_envelope(
            &client_keys.req_key,
            br#"{"token":"ABC","device_id":"d1"}"#,
            b"req\nPOST\n/pair",
        )
        .unwrap();
        let req_wire = serde_json::to_vec(&req_env).unwrap();

        // Server side derives identical keys and decrypts
        let server_keys = server.derive_session_keys(&eph_pub_b64).unwrap();
        assert_eq!(*client_keys.req_key, *server_keys.req_key);
        assert_eq!(*client_keys.resp_key, *server_keys.resp_key);
        let plain_req = server
            .decrypt_request(&server_keys, "POST", "/pair", &req_wire)
            .unwrap();
        assert_eq!(plain_req, br#"{"token":"ABC","device_id":"d1"}"#);

        // Wrong path/method AAD rejected
        assert!(server
            .decrypt_request(&server_keys, "GET", "/pair", &req_wire)
            .is_err());
        assert!(server
            .decrypt_request(&server_keys, "POST", "/status", &req_wire)
            .is_err());

        // Tampered ciphertext rejected
        let mut bad_env: E2eeEnvelope = serde_json::from_slice(&req_wire).unwrap();
        let mut ct_bytes = URL_SAFE_NO_PAD.decode(&bad_env.ct).unwrap();
        ct_bytes[0] ^= 0xFF;
        bad_env.ct = URL_SAFE_NO_PAD.encode(ct_bytes);
        assert!(server
            .decrypt_request(&server_keys, "POST", "/pair", &serde_json::to_vec(&bad_env).unwrap())
            .is_err());

        // Response roundtrip & wrong status AAD rejected
        let resp_wire = server
            .encrypt_response(&server_keys, "POST", "/pair", 200, br#"{"paired":true}"#)
            .unwrap();
        let resp_env: E2eeEnvelope = serde_json::from_slice(&resp_wire).unwrap();
        let plain_resp = decrypt_envelope(&client_keys.resp_key, &resp_env, b"resp\nPOST\n/pair\n200").unwrap();
        assert_eq!(plain_resp, br#"{"paired":true}"#);
        assert!(decrypt_envelope(&client_keys.resp_key, &resp_env, b"resp\nPOST\n/pair\n403").is_err());

        // Telemetry roundtrip + key rotation invalidates old key
        let old_tkey = server.telemetry_key_b64url().to_string();
        let enc_t = server.encrypt_telemetry(r#"{"cpu_percent":12.5}"#).unwrap();
        assert!(!enc_t.contains("cpu_percent"));
        assert_eq!(
            decrypt_telemetry_for_test(&old_tkey, &enc_t).unwrap(),
            r#"{"cpu_percent":12.5}"#
        );
        server.rotate_telemetry_key().unwrap();
        let enc_t2 = server.encrypt_telemetry(r#"{"cpu_percent":20.0}"#).unwrap();
        assert!(decrypt_telemetry_for_test(&old_tkey, &enc_t2).is_err());
        let new_tkey = server.telemetry_key_b64url().to_string();
        assert_eq!(
            decrypt_telemetry_for_test(&new_tkey, &enc_t2).unwrap(),
            r#"{"cpu_percent":20.0}"#
        );
    }
}
