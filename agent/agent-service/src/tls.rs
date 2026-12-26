//! Self-signed TLS certificate generation, persistence, and SHA-256 pinning fingerprint.

use anyhow::{Context, Result};
use axum_server::tls_rustls::RustlsConfig;
use rcgen::{generate_simple_self_signed, CertifiedKey};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

pub struct TlsIdentity {
    pub cert_pem: Vec<u8>,
    pub key_pem: Vec<u8>,
    pub fingerprint_sha256: String,
}

impl TlsIdentity {
    /// Load an existing certificate/key pair from `dir`, or generate and persist a new one.
    pub fn load_or_create(dir: &Path, laptop_name: &str) -> Result<Self> {
        fs::create_dir_all(dir)
            .with_context(|| format!("failed to create data directory {}", dir.display()))?;

        let cert_path = dir.join("cert.pem");
        let key_path = dir.join("key.pem");

        let (cert_pem, key_pem) = if cert_path.exists() && key_path.exists() {
            let cert = fs::read(&cert_path).context("failed to read cert.pem")?;
            let key = fs::read(&key_path).context("failed to read key.pem")?;
            (cert, key)
        } else {
            let mut sans = vec![
                "localhost".to_string(),
                "127.0.0.1".to_string(),
                laptop_name.to_string(),
            ];
            sans.dedup();
            let CertifiedKey { cert, key_pair } = generate_simple_self_signed(sans)
                .context("failed to generate self-signed TLS certificate")?;
            let cert_pem = cert.pem().into_bytes();
            let key_pem = key_pair.serialize_pem().into_bytes();
            fs::write(&cert_path, &cert_pem).context("failed to write cert.pem")?;
            fs::write(&key_path, &key_pem).context("failed to write key.pem")?;
            (cert_pem, key_pem)
        };

        let fingerprint_sha256 = compute_cert_fingerprint(&cert_pem)?;
        Ok(Self {
            cert_pem,
            key_pem,
            fingerprint_sha256,
        })
    }

    pub async fn to_rustls_config(&self) -> Result<RustlsConfig> {
        RustlsConfig::from_pem(self.cert_pem.clone(), self.key_pem.clone())
            .await
            .context("failed to build RustlsConfig from PEM")
    }
}

/// Computes colon-separated uppercase SHA-256 fingerprint of the DER certificate bytes.
pub fn compute_cert_fingerprint(cert_pem: &[u8]) -> Result<String> {
    let der = pem_to_der(cert_pem).context("failed to decode certificate PEM")?;
    let digest = Sha256::digest(&der);
    let hex_upper = hex::encode_upper(digest);
    let grouped = hex_upper
        .as_bytes()
        .chunks(2)
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or("00"))
        .collect::<Vec<_>>()
        .join(":");
    Ok(grouped)
}

fn pem_to_der(pem: &[u8]) -> Result<Vec<u8>> {
    use base64::Engine;
    let text = std::str::from_utf8(pem).context("PEM is not valid UTF-8")?;
    let b64: String = text
        .lines()
        .filter(|line| !line.starts_with("-----") && !line.trim().is_empty())
        .collect();
    base64::engine::general_purpose::STANDARD
        .decode(b64)
        .context("invalid base64 inside PEM")
}
