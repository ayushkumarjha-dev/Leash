//! Self-signed TLS certificate generation (365-730 day validity with IP/DNS SANs),
//! DPAPI-protected private key persistence, and leaf SHA-256 pinning fingerprint via `rustls-pemfile`.

use crate::win_security;
use anyhow::{Context, Result};
use axum_server::tls_rustls::RustlsConfig;
use chrono::{Datelike, Duration, Utc};
use rcgen::{date_time_ymd, CertificateParams, DistinguishedName, DnType, KeyPair, SanType};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Cursor;
use std::net::IpAddr;
use std::path::Path;
use zeroize::Zeroizing;

const KEY_ENTROPY: &[u8] = b"Leash-TLS-Key-v1";
pub const CERT_VALIDITY_DAYS: i64 = 398;

pub struct TlsIdentity {
    pub cert_pem: Vec<u8>,
    pub key_pem: Zeroizing<Vec<u8>>,
    pub fingerprint_sha256: String,
}

impl TlsIdentity {
    /// Load an existing certificate/key pair from `dir`, or generate and persist a new one.
    /// `key.pem` is sealed with machine-scoped DPAPI (legacy plaintext migrated transparently).
    pub fn load_or_create(dir: &Path, laptop_name: &str) -> Result<Self> {
        fs::create_dir_all(dir)
            .with_context(|| format!("failed to create data directory {}", dir.display()))?;

        let cert_path = dir.join("cert.pem");
        let key_path = dir.join("key.pem");

        let (cert_pem, key_pem) = if cert_path.exists() && key_path.exists() {
            let cert = fs::read(&cert_path).context("failed to read cert.pem")?;
            let (key, was_legacy) = win_security::read_protected_secret(&key_path, KEY_ENTROPY)
                .context("failed to read key.pem (fail-closed)")?;
            if was_legacy {
                let mut cursor = Cursor::new(&key[..]);
                if rustls_pemfile::private_key(&mut cursor)
                    .ok()
                    .flatten()
                    .is_some()
                {
                    win_security::migrate_legacy_secret(&key_path, &key, KEY_ENTROPY);
                } else {
                    anyhow::bail!("corrupt legacy key.pem (fail-closed; refusing to overwrite)");
                }
            }
            (cert, key)
        } else if cert_path.exists() || key_path.exists() {
            anyhow::bail!("incomplete TLS identity on disk (only one of cert.pem/key.pem exists); refusing to overwrite");
        } else {
            let params = build_cert_params(laptop_name, None)?;
            let key_pair = KeyPair::generate().context("failed to generate TLS key pair")?;
            let cert = params
                .self_signed(&key_pair)
                .context("failed to generate self-signed TLS certificate")?;
            let cert_pem = cert.pem().into_bytes();
            let key_pem = Zeroizing::new(key_pair.serialize_pem().into_bytes());
            win_security::write_atomic(&cert_path, &cert_pem).context("failed to write cert.pem")?;
            win_security::write_protected_secret(&key_path, &key_pem, KEY_ENTROPY)
                .context("failed to write DPAPI-protected key.pem")?;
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
        RustlsConfig::from_pem(self.cert_pem.clone(), self.key_pem.to_vec())
            .await
            .context("failed to build RustlsConfig from PEM")
    }
}

pub fn build_cert_params(laptop_name: &str, extra_ip: Option<IpAddr>) -> Result<CertificateParams> {
    let now = Utc::now();
    let start = now - Duration::days(1);
    let end = now + Duration::days(CERT_VALIDITY_DAYS);

    let mut params = CertificateParams::default();
    params.not_before = date_time_ymd(start.year(), start.month() as u8, start.day() as u8);
    params.not_after = date_time_ymd(end.year(), end.month() as u8, end.day() as u8);

    let mut dn = DistinguishedName::new();
    let safe_cn: String = laptop_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
        .take(64)
        .collect();
    dn.push(
        DnType::CommonName,
        if safe_cn.trim().is_empty() {
            "Leash".to_string()
        } else {
            safe_cn.trim().to_string()
        },
    );
    params.distinguished_name = dn;

    let mut sans = Vec::new();
    if let Ok(dns) = "localhost".to_string().try_into() {
        sans.push(SanType::DnsName(dns));
    }
    sans.push(SanType::IpAddress(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)));
    sans.push(SanType::IpAddress(IpAddr::V6(std::net::Ipv6Addr::LOCALHOST)));
    if let Some(ip) = extra_ip {
        if !ip.is_loopback() && !ip.is_unspecified() {
            sans.push(SanType::IpAddress(ip));
        }
    }
    let clean_host: String = laptop_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(63)
        .collect();
    if !clean_host.is_empty() && !clean_host.eq_ignore_ascii_case("localhost") {
        if let Ok(dns) = clean_host.try_into() {
            sans.push(SanType::DnsName(dns));
        }
    }
    params.subject_alt_names = sans;
    Ok(params)
}

/// Computes colon-separated uppercase SHA-256 fingerprint of the **leaf** DER certificate
/// parsed strictly with `rustls-pemfile` (`SEC-19`).
pub fn compute_cert_fingerprint(cert_pem: &[u8]) -> Result<String> {
    let mut cursor = Cursor::new(cert_pem);
    let first = rustls_pemfile::certs(&mut cursor)
        .next()
        .ok_or_else(|| anyhow::anyhow!("no CERTIFICATE block found in PEM"))?
        .context("failed to parse certificate PEM via rustls-pemfile")?;

    let digest = Sha256::digest(first.as_ref());
    let hex_upper = hex::encode_upper(digest);
    let grouped = hex_upper
        .as_bytes()
        .chunks(2)
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or("00"))
        .collect::<Vec<_>>()
        .join(":");
    Ok(grouped)
}
