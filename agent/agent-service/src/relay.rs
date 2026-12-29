//! Outbound WebSocket relay client connecting `LeashService` to a Cloudflare Worker
//! (`wss://<worker>/relay/agent`) with:
//! - Strict `https://` URL validation (no userinfo/query/fragment/subpath; blocks loopback/private/link-local unless test/override) (`SEC-05`)
//! - Per-device `room_id` isolation sent as `X-Relay-Room` on both `/relay/agent` and `/relay/probe` (`SEC-01`)
//! - Non-evicting HTTPS/1.1 `GET /relay/probe` via `tokio-rustls` + `webpki-roots` (`SEC-01`)
//! - DPAPI-protected `relay.json` with transparent legacy migration (`SEC-04`, `SEC-45`)
//! - E2EE v1 encrypted telemetry frames (`SEC-02`)
//! - Bounded concurrent `dispatch_local` with Axum `ViaRelay(true)` / `RelayAuthOnly(true)` extensions,
//!   strict route/method/header allowlist, WebSocket frame caps, and tracked watcher handle (`SEC-17`, `SEC-23`)

use crate::api::{RelayAuthOnly, ViaRelay};
use crate::e2ee::E2eeIdentity;
use crate::photos::is_valid_photo_id;
use crate::telemetry::TelemetryHub;
use crate::win_security;
use axum::body::Body;
use axum::http::{HeaderName, HeaderValue, Method, Request};
use axum::Router;
use base64::Engine;
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use rand::RngCore;
use rustls::pki_types::ServerName;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, Notify, Semaphore};
use tokio::task::JoinHandle;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;
use tracing::{info, warn};
use url::{Host, Url};
use zeroize::Zeroizing;

const BACKOFF_SCHEDULE_SECS: [u64; 4] = [1, 2, 5, 10];
const HEARTBEAT_INTERVAL_SECS: u64 = 25;
const PONG_TIMEOUT_SECS: u64 = 12;
const RELAY_ENTROPY: &[u8] = b"Leash-Relay-Config-v1";
const MAX_WS_MESSAGE_BYTES: usize = 1024 * 1024;
const MAX_INBOUND_BODY_BYTES: usize = 256 * 1024;
const MAX_OUTBOUND_BODY_BYTES: usize = 8 * 1024 * 1024;
const MAX_CONCURRENT_DISPATCH: usize = 16;

const ALLOWED_REQ_HEADERS: &[&str] = &[
    "content-type",
    "x-device-id",
    "x-timestamp",
    "x-nonce",
    "x-signature",
    "x-leash-e2ee",
    "x-leash-e2ee-eph",
    "accept",
];

const ALLOWED_RESP_HEADERS: &[&str] = &[
    "content-type",
    "x-leash-e2ee",
    "cache-control",
    "x-content-type-options",
    "content-disposition",
];

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RelayConfig {
    pub relay_url: String,
    #[serde(default)]
    pub relay_token: String,
    #[serde(default)]
    pub room_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RelayStatusSnapshot {
    pub state: String, // "idle" | "connecting" | "connected" | "offline"
    pub error: Option<String>,
}

pub fn generate_room_id() -> String {
    let mut raw = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut raw);
    hex::encode(raw)
}

pub fn is_valid_room_id(room: &str) -> bool {
    (8..=64).contains(&room.len())
        && room
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn allow_local_relay_override() -> bool {
    cfg!(test)
        || std::env::var("LAPTOPCONTROL_ALLOW_LOCAL_RELAY")
            .map(|v| v == "1")
            .unwrap_or(false)
}

/// Strictly validates a relay base URL (`https://` only, no userinfo/query/fragment/subpath,
/// rejects loopback/private/link-local/unspecified/multicast targets unless test or explicit override).
pub fn validate_relay_url(raw: &str, allow_local: bool) -> Result<(Url, String), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter a valid Cloudflare Worker URL starting with https://.".to_string());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Relay URL contains invalid whitespace or control characters.".to_string());
    }
    let parsed = Url::parse(trimmed)
        .map_err(|_| "Enter a valid Cloudflare Worker URL starting with https://.".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Relay URL must use https:// (cleartext http:// and ws:// are rejected).".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Relay URL must not include username or password.".to_string());
    }
    if parsed.fragment().is_some() || parsed.query().is_some() {
        return Err("Relay URL must not include query parameters or fragments.".to_string());
    }
    if parsed.path() != "/" && !parsed.path().is_empty() {
        return Err("Relay URL must be the base Worker origin without a path.".to_string());
    }
    let host = parsed
        .host()
        .ok_or_else(|| "Relay URL is missing a host.".to_string())?;

    if !allow_local {
        match host {
            Host::Domain(d) => {
                let lower = d.to_ascii_lowercase();
                if lower == "localhost"
                    || lower.ends_with(".localhost")
                    || lower.ends_with(".local")
                {
                    return Err("Relay URL must not point to localhost or .local domains.".to_string());
                }
            }
            Host::Ipv4(ip) => {
                if is_blocked_ipv4(ip) {
                    return Err("Relay URL must not target private, loopback, or link-local IP addresses.".to_string());
                }
            }
            Host::Ipv6(ip) => {
                if is_blocked_ipv6(ip) {
                    return Err("Relay URL must not target private, loopback, or link-local IPv6 addresses.".to_string());
                }
            }
        }
    }

    let origin = parsed.origin().ascii_serialization();
    Ok((parsed, origin))
}

fn is_blocked_ipv4(ip: std::net::Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_broadcast()
        || (o[0] == 100 && (64..=127).contains(&o[1]))
}

fn is_blocked_ipv6(ip: std::net::Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_blocked_ipv4(v4);
    }
    let seg0 = ip.segments()[0];
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (seg0 & 0xfe00) == 0xfc00 // unique local fc00::/7
        || (seg0 & 0xffc0) == 0xfe80 // link-local fe80::/10
}

pub fn validate_relay_token(token: &str) -> Result<Zeroizing<String>, String> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err("Enter your Cloudflare relay token.".to_string());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Relay token contains invalid characters.".to_string());
    }
    HeaderValue::from_str(trimmed)
        .map_err(|_| "Relay token contains invalid characters.".to_string())?;
    Ok(Zeroizing::new(trimmed.to_string()))
}

struct RelayHandles {
    url: Option<String>,
    room_id: Option<String>,
    client_task: Option<JoinHandle<()>>,
    watcher_task: Option<JoinHandle<()>>,
}

#[derive(Clone)]
pub struct RelayManager {
    data_dir: PathBuf,
    router: Router,
    telemetry: TelemetryHub,
    e2ee: E2eeIdentity,
    inner: Arc<Mutex<RelayHandles>>,
    status: Arc<Mutex<RelayStatusSnapshot>>,
    reconnect_now: Arc<Notify>,
}

impl RelayManager {
    pub fn new(
        data_dir: PathBuf,
        router: Router,
        telemetry: TelemetryHub,
        e2ee: E2eeIdentity,
    ) -> Self {
        let reconnect_now = Arc::new(Notify::new());
        let mgr = Self {
            data_dir: data_dir.clone(),
            router,
            telemetry,
            e2ee,
            inner: Arc::new(Mutex::new(RelayHandles {
                url: None,
                room_id: None,
                client_task: None,
                watcher_task: None,
            })),
            status: Arc::new(Mutex::new(RelayStatusSnapshot {
                state: "idle".to_string(),
                error: None,
            })),
            reconnect_now,
        };
        if let Some(cfg) = load_relay_config(&data_dir) {
            mgr.apply_config(cfg);
        }
        mgr
    }

    pub fn current_url(&self) -> Option<String> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).url.clone()
    }

    pub fn current_room_id(&self) -> Option<String> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .room_id
            .clone()
    }

    pub fn status(&self) -> RelayStatusSnapshot {
        self.status.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Validates, persists (DPAPI-protected `relay.json`), and connects the relay client.
    /// Returns the normalized active `room_id` (or `None` when cleared).
    pub fn save_and_connect(&self, cfg: RelayConfig) -> anyhow::Result<Option<String>> {
        let path = self.data_dir.join("relay.json");
        if cfg.relay_url.trim().is_empty() {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(handle) = guard.client_task.take() {
                handle.abort();
            }
            if let Some(handle) = guard.watcher_task.take() {
                handle.abort();
            }
            guard.url = None;
            guard.room_id = None;
            *self.status.lock().unwrap_or_else(|e| e.into_inner()) = RelayStatusSnapshot {
                state: "idle".to_string(),
                error: None,
            };
            return Ok(None);
        }

        let (_, clean_url) =
            validate_relay_url(&cfg.relay_url, allow_local_relay_override()).map_err(anyhow::Error::msg)?;
        let clean_token = validate_relay_token(&cfg.relay_token).map_err(anyhow::Error::msg)?;
        let room_id = if cfg.room_id.trim().is_empty() {
            // Preserve existing room_id if updating token/URL for same install.
            self.current_room_id()
                .filter(|r| is_valid_room_id(r))
                .unwrap_or_else(generate_room_id)
        } else if is_valid_room_id(cfg.room_id.trim()) {
            cfg.room_id.trim().to_string()
        } else {
            anyhow::bail!("Invalid room_id format");
        };

        let clean_cfg = RelayConfig {
            relay_url: clean_url,
            relay_token: clean_token.to_string(),
            room_id: room_id.clone(),
        };
        persist_relay_config(&path, &clean_cfg)?;
        self.apply_config(clean_cfg);
        Ok(Some(room_id))
    }

    fn apply_config(&self, cfg: RelayConfig) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(old) = guard.client_task.take() {
            old.abort();
        }
        if let Some(old_w) = guard.watcher_task.take() {
            old_w.abort();
        }
        let url_copy = cfg.relay_url.clone();
        let room_copy = cfg.room_id.clone();
        info!(room_id = %room_copy, "Cloudflare Worker relay configured: {url_copy}");
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = RelayStatusSnapshot {
            state: "connecting".to_string(),
            error: None,
        };
        let (client_handle, watcher_handle) = spawn_relay_client(
            cfg,
            self.router.clone(),
            self.telemetry.clone(),
            self.e2ee.clone(),
            self.status.clone(),
            self.reconnect_now.clone(),
        );
        guard.url = Some(url_copy);
        guard.room_id = Some(room_copy);
        guard.client_task = Some(client_handle);
        guard.watcher_task = Some(watcher_handle);
    }
}

fn persist_relay_config(path: &Path, cfg: &RelayConfig) -> anyhow::Result<()> {
    let json = Zeroizing::new(serde_json::to_vec_pretty(cfg)?);
    win_security::write_protected_secret(path, &json, RELAY_ENTROPY)
}

/// Builds the exact non-evicting HTTPS/1.1 `GET /relay/probe` request (`SEC-01`).
pub fn build_probe_http_request(
    host_header: &str,
    relay_token: &str,
    room_id: Option<&str>,
) -> Result<Vec<u8>, String> {
    let token = validate_relay_token(relay_token)?;
    let mut req = format!(
        "GET /relay/probe HTTP/1.1\r\nHost: {host_header}\r\nX-Relay-Token: {}\r\n",
        token.as_str()
    );
    if let Some(room) = room_id.map(str::trim).filter(|s| !s.is_empty()) {
        if !is_valid_room_id(room) {
            return Err("Invalid room_id format.".to_string());
        }
        req.push_str(&format!("X-Relay-Room: {room}\r\n"));
    }
    req.push_str("Connection: close\r\n\r\n");
    Ok(req.into_bytes())
}

fn build_tls_client_config() -> Result<Arc<rustls::ClientConfig>, String> {
    let mut root_store = rustls::RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[allow(deprecated)]
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|_| "Failed to configure TLS protocol versions.".to_string())?
    .with_root_certificates(root_store)
    .with_no_client_auth();
    Ok(Arc::new(config))
}

/// Non-evicting pre-save connectivity & token verification using HTTPS/1.1 `GET /relay/probe`.
/// Never opens a WebSocket to `/relay/agent`, so live agents are NEVER evicted (`SEC-01`).
pub async fn probe_relay(
    relay_url: &str,
    relay_token: &str,
    room_id: Option<&str>,
) -> Result<(), String> {
    let (parsed, _origin) = validate_relay_url(relay_url, allow_local_relay_override())?;
    let host_str = parsed
        .host_str()
        .ok_or_else(|| "Relay URL is missing a host.".to_string())?
        .to_string();
    let port = parsed.port_or_known_default().unwrap_or(443);
    let host_header = if port == 443 {
        host_str.clone()
    } else {
        format!("{host_str}:{port}")
    };
    let request_bytes = Zeroizing::new(build_probe_http_request(&host_header, relay_token, room_id)?);

    let tls_cfg = build_tls_client_config()?;
    let connector = TlsConnector::from(tls_cfg);
    let server_name_str = host_str.trim_start_matches('[').trim_end_matches(']').to_string();
    let server_name = ServerName::try_from(server_name_str)
        .map_err(|_| "Relay host is not a valid TLS server name.".to_string())?;

    let start = Instant::now();
    let probe_fut = async move {
        let tcp = tokio::net::TcpStream::connect((host_str.as_str(), port))
            .await
            .map_err(|_| "Could not connect to relay host.".to_string())?;
        let mut tls = connector
            .connect(server_name, tcp)
            .await
            .map_err(|_| "TLS handshake with relay failed.".to_string())?;
        tls.write_all(&request_bytes)
            .await
            .map_err(|_| "Failed to send probe request to relay.".to_string())?;
        tls.flush()
            .await
            .map_err(|_| "Failed to flush probe request to relay.".to_string())?;

        let mut buf = vec![0u8; 8192];
        let n = tls
            .read(&mut buf)
            .await
            .map_err(|_| "Failed to read probe response from relay.".to_string())?;
        if n == 0 {
            return Err("Relay closed connection without responding.".to_string());
        }
        let text = String::from_utf8_lossy(&buf[..n]);
        let status_code = parse_http_status_line(&text)?;
        match status_code {
            200..=299 => {
                info!(
                    elapsed_ms = start.elapsed().as_millis() as u64,
                    "Relay non-evicting /relay/probe succeeded"
                );
                Ok(())
            }
            401 | 403 => Err(
                "Relay rejected the token (HTTP 401/403). Check your RELAY_TOKEN and try again."
                    .to_string(),
            ),
            404 => Err(
                "Relay does not support /relay/probe. Update and redeploy the Cloudflare Worker."
                    .to_string(),
            ),
            503 => Err(
                "Relay rejected the request (HTTP 503). Verify RELAY_TOKEN (>=32 chars) is set on the Worker."
                    .to_string(),
            ),
            code => Err(format!("Relay probe returned unexpected HTTP {code}.")),
        }
    };

    tokio::time::timeout(Duration::from_secs(8), probe_fut)
        .await
        .map_err(|_| {
            "Timed out reaching the Cloudflare relay (8s). Check the URL and internet connection."
                .to_string()
        })?
}

fn parse_http_status_line(resp: &str) -> Result<u16, String> {
    let first_line = resp
        .lines()
        .next()
        .ok_or_else(|| "Empty HTTP response from relay.".to_string())?;
    let mut parts = first_line.split_whitespace();
    let proto = parts.next().unwrap_or("");
    if !proto.starts_with("HTTP/1.") {
        return Err("Unexpected non-HTTP/1.x response from relay.".to_string());
    }
    let code_str = parts
        .next()
        .ok_or_else(|| "Malformed HTTP status line from relay.".to_string())?;
    code_str
        .parse::<u16>()
        .map_err(|_| "Invalid HTTP status code from relay.".to_string())
}

#[derive(Debug, Deserialize)]
struct IncomingMessage {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    method: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    headers: HashMap<String, String>,
    #[serde(default)]
    body_b64: String,
    #[serde(default)]
    count: usize,
}

#[derive(Debug, Serialize)]
struct TunnelResponse {
    #[serde(rename = "type")]
    kind: &'static str,
    id: String,
    status: u16,
    headers: HashMap<String, String>,
    body_b64: String,
}

pub fn load_relay_config(data_dir: &Path) -> Option<RelayConfig> {
    let allow_local = allow_local_relay_override();

    if let Ok(url) = std::env::var("LAPTOPCONTROL_RELAY_URL") {
        let trimmed = url.trim().to_string();
        if !trimmed.is_empty() {
            let token = std::env::var("LAPTOPCONTROL_RELAY_TOKEN").unwrap_or_default();
            let room_env = std::env::var("LAPTOPCONTROL_RELAY_ROOM").unwrap_or_default();
            if let (Ok((_, clean_url)), Ok(clean_tok)) = (
                validate_relay_url(&trimmed, allow_local),
                validate_relay_token(&token),
            ) {
                let room_id = if is_valid_room_id(room_env.trim()) {
                    room_env.trim().to_string()
                } else {
                    generate_room_id()
                };
                return Some(RelayConfig {
                    relay_url: clean_url,
                    relay_token: clean_tok.to_string(),
                    room_id,
                });
            }
            warn!("Ignoring invalid LAPTOPCONTROL_RELAY_URL/TOKEN environment configuration");
            return None;
        }
    }

    let file_path = data_dir.join("relay.json");
    if !file_path.exists() {
        return None;
    }
    let (plain, was_legacy) = match win_security::read_protected_secret(&file_path, RELAY_ENTROPY) {
        Ok(p) => p,
        Err(err) => {
            warn!("Failed to read DPAPI-protected relay.json (fail-closed): {err}");
            return None;
        }
    };
    let mut cfg: RelayConfig = match serde_json::from_slice(&plain) {
        Ok(c) => c,
        Err(err) => {
            warn!("Ignoring corrupt relay.json: {err}");
            return None;
        }
    };
    if cfg.relay_url.trim().is_empty() {
        return None;
    }
    let (_, clean_url) = match validate_relay_url(&cfg.relay_url, allow_local) {
        Ok(u) => u,
        Err(err) => {
            warn!("Rejecting persisted relay.json URL ({err})");
            return None;
        }
    };
    let clean_tok = match validate_relay_token(&cfg.relay_token) {
        Ok(t) => t,
        Err(err) => {
            warn!("Rejecting persisted relay.json token ({err})");
            return None;
        }
    };
    let mut need_persist = was_legacy;
    if !is_valid_room_id(cfg.room_id.trim()) {
        cfg.room_id = generate_room_id();
        need_persist = true;
    }
    cfg.relay_url = clean_url;
    cfg.relay_token = clean_tok.to_string();
    if need_persist {
        if let Err(err) = persist_relay_config(&file_path, &cfg) {
            warn!("Failed to persist generated room_id to relay.json: {err}");
        }
    }
    Some(cfg)
}

pub fn backoff_secs_for_attempt(attempt: usize) -> u64 {
    let idx = attempt.min(BACKOFF_SCHEDULE_SECS.len() - 1);
    BACKOFF_SCHEDULE_SECS[idx]
}

fn current_route_ip() -> Option<IpAddr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:80").ok()?;
    Some(sock.local_addr().ok()?.ip())
}

pub fn spawn_relay_client(
    cfg: RelayConfig,
    router: Router,
    telemetry: TelemetryHub,
    e2ee: E2eeIdentity,
    status: Arc<Mutex<RelayStatusSnapshot>>,
    reconnect_now: Arc<Notify>,
) -> (JoinHandle<()>, JoinHandle<()>) {
    // Tracked sleep/wake and outbound-route-change watcher (aborted on reconfigure, `SEC-23`).
    let notify_watcher = reconnect_now.clone();
    let watcher_handle = tokio::spawn(async move {
        let mut last_wall = Utc::now().timestamp();
        let mut last_ip = current_route_ip();
        let mut ticker = tokio::time::interval(Duration::from_secs(3));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        ticker.tick().await;
        loop {
            ticker.tick().await;
            let now_wall = Utc::now().timestamp();
            let now_ip = current_route_ip();
            let wall_jumped = now_wall.abs_diff(last_wall) > 8;
            let ip_changed = now_ip != last_ip;
            if wall_jumped || ip_changed {
                info!(
                    wall_jumped,
                    ip_changed,
                    "Sleep/wake or network change detected — reconnecting relay immediately"
                );
                notify_watcher.notify_waiters();
            }
            last_wall = now_wall;
            last_ip = now_ip;
        }
    });

    let client_handle = tokio::spawn(async move {
        let mut attempt: usize = 0;
        loop {
            *status.lock().unwrap_or_else(|e| e.into_inner()) = RelayStatusSnapshot {
                state: "connecting".to_string(),
                error: None,
            };
            let started = Instant::now();
            match run_once(&cfg, &router, &telemetry, &e2ee, &status, &reconnect_now).await {
                Ok(connected) => {
                    if connected {
                        attempt = 0;
                    }
                    *status.lock().unwrap_or_else(|e| e.into_inner()) = RelayStatusSnapshot {
                        state: "offline".to_string(),
                        error: Some("Relay disconnected; reconnecting…".to_string()),
                    };
                    let delay = backoff_secs_for_attempt(attempt);
                    warn!(
                        session_ms = started.elapsed().as_millis() as u64,
                        retry_in_secs = delay,
                        "Cloudflare relay disconnected; reconnecting"
                    );
                    if !connected {
                        attempt = attempt.saturating_add(1);
                    }
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(delay)) => {}
                        _ = reconnect_now.notified() => {
                            attempt = 0;
                            info!("Immediate relay reconnect triggered");
                        }
                    }
                }
                Err(err) => {
                    let msg = err.to_string();
                    let delay = backoff_secs_for_attempt(attempt);
                    *status.lock().unwrap_or_else(|e| e.into_inner()) = RelayStatusSnapshot {
                        state: "offline".to_string(),
                        error: Some(msg.clone()),
                    };
                    warn!(retry_in_secs = delay, "Cloudflare relay error: {msg}");
                    attempt = attempt.saturating_add(1);
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(delay)) => {}
                        _ = reconnect_now.notified() => {
                            attempt = 0;
                            info!("Immediate relay reconnect triggered after error");
                        }
                    }
                }
            }
        }
    });

    (client_handle, watcher_handle)
}

async fn run_once(
    cfg: &RelayConfig,
    router: &Router,
    telemetry: &TelemetryHub,
    e2ee: &E2eeIdentity,
    status: &Arc<Mutex<RelayStatusSnapshot>>,
    reconnect_now: &Arc<Notify>,
) -> anyhow::Result<bool> {
    let (mut parsed, origin) =
        validate_relay_url(&cfg.relay_url, allow_local_relay_override()).map_err(anyhow::Error::msg)?;
    let clean_tok = validate_relay_token(&cfg.relay_token).map_err(anyhow::Error::msg)?;
    parsed
        .set_scheme("wss")
        .map_err(|_| anyhow::anyhow!("failed to switch relay URL to wss://"))?;
    parsed.set_path("/relay/agent");

    let mut req = parsed.as_str().into_client_request()?;
    req.headers_mut().insert(
        "X-Relay-Token",
        HeaderValue::from_str(clean_tok.as_str())?,
    );
    if is_valid_room_id(cfg.room_id.trim()) {
        req.headers_mut().insert(
            "X-Relay-Room",
            HeaderValue::from_str(cfg.room_id.trim())?,
        );
    }

    let mut ws_cfg = WebSocketConfig::default();
    ws_cfg.max_frame_size = Some(MAX_WS_MESSAGE_BYTES);
    ws_cfg.max_message_size = Some(MAX_WS_MESSAGE_BYTES);

    let connect_start = Instant::now();
    let (ws_stream, _) = tokio::time::timeout(
        Duration::from_secs(10),
        tokio_tungstenite::connect_async_with_config(req, Some(ws_cfg), false),
    )
    .await
    .map_err(|_| anyhow::anyhow!("Relay connect timeout (10s)"))??;
    info!(
        relay_connect_ms = connect_start.elapsed().as_millis() as u64,
        "Connected to Cloudflare Worker relay at {origin}"
    );
    *status.lock().unwrap_or_else(|e| e.into_inner()) = RelayStatusSnapshot {
        state: "connected".to_string(),
        error: None,
    };

    let (mut write, mut read) = ws_stream.split();
    let mut rx = telemetry.subscribe();
    let mut ping_interval = tokio::time::interval(Duration::from_secs(HEARTBEAT_INTERVAL_SECS));
    ping_interval.tick().await;
    let mut awaiting_pong_since: Option<Instant> = None;
    let mut pong_deadline = tokio::time::interval(Duration::from_secs(2));
    pong_deadline.tick().await;
    let mut active_clients: usize = 0;

    // Bounded concurrent dispatch channel so slow requests (e.g. 12s /camera)
    // never head-of-line-block pings or /power (`SEC-23`).
    let (resp_tx, mut resp_rx) = mpsc::channel::<String>(64);
    let dispatch_sem = Arc::new(Semaphore::new(MAX_CONCURRENT_DISPATCH));

    loop {
        tokio::select! {
            _ = reconnect_now.notified() => {
                let _ = write.close().await;
                return Ok(true);
            }
            Some(resp_json) = resp_rx.recv() => {
                if write.send(Message::Text(resp_json)).await.is_err() {
                    break;
                }
            }
            _ = ping_interval.tick() => {
                if write.send(Message::Text("ping".to_string())).await.is_err() {
                    break;
                }
                awaiting_pong_since = Some(Instant::now());
            }
            _ = pong_deadline.tick() => {
                if let Some(sent_at) = awaiting_pong_since {
                    if sent_at.elapsed() >= Duration::from_secs(PONG_TIMEOUT_SECS) {
                        warn!("Relay heartbeat pong timeout ({}s); reconnecting", PONG_TIMEOUT_SECS);
                        break;
                    }
                }
            }
            sample = rx.recv() => {
                if active_clients > 0 {
                    if let Ok(s) = sample {
                        if let Ok(plain_json) = serde_json::to_string(&s) {
                            if let Ok(enc_payload) = e2ee.encrypt_telemetry(&plain_json) {
                                let envelope = serde_json::json!({
                                    "type": "telemetry",
                                    "payload": enc_payload,
                                })
                                .to_string();
                                if write.send(Message::Text(envelope)).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            incoming = read.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if text == "pong" {
                            awaiting_pong_since = None;
                            continue;
                        }
                        if let Ok(msg) = serde_json::from_str::<IncomingMessage>(&text) {
                            match msg.kind.as_str() {
                                "clients_changed" => {
                                    let prev = active_clients;
                                    active_clients = msg.count;
                                    info!(relay_clients = active_clients, "Relay client count changed");
                                    if prev == 0 && active_clients > 0 {
                                        let latest = telemetry.latest();
                                        if let Ok(plain_json) = serde_json::to_string(&latest) {
                                            if let Ok(enc_payload) = e2ee.encrypt_telemetry(&plain_json) {
                                                let envelope = serde_json::json!({
                                                    "type": "telemetry",
                                                    "payload": enc_payload,
                                                })
                                                .to_string();
                                                if write.send(Message::Text(envelope)).await.is_err() {
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                                "http_request" => {
                                    let permit = match dispatch_sem.clone().try_acquire_owned() {
                                        Ok(p) => p,
                                        Err(_) => {
                                            let busy = error_tunnel_response(msg.id, 503, "RELAY_BUSY", "too many concurrent requests");
                                            if let Ok(j) = serde_json::to_string(&busy) {
                                                let _ = resp_tx.try_send(j);
                                            }
                                            continue;
                                        }
                                    };
                                    let router_clone = router.clone();
                                    let tx_clone = resp_tx.clone();
                                    tokio::spawn(async move {
                                        let _permit = permit;
                                        let req_start = Instant::now();
                                        let path = msg.path.clone();
                                        let resp = dispatch_local(router_clone, msg).await;
                                        info!(
                                            path = %path,
                                            status = resp.status,
                                            relay_req_ms = req_start.elapsed().as_millis() as u64,
                                            "Handled relayed request"
                                        );
                                        if let Ok(json) = serde_json::to_string(&resp) {
                                            let _ = tx_clone.send(json).await;
                                        }
                                    });
                                }
                                _ => {}
                            }
                        }
                    }
                    Some(Ok(Message::Pong(_))) => {
                        awaiting_pong_since = None;
                    }
                    Some(Ok(Message::Ping(p))) => {
                        if write.send(Message::Pong(p)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(err)) => return Err(err.into()),
                    _ => {}
                }
            }
        }
    }

    Ok(true)
}

fn is_allowed_tunnel_route(method: &Method, path: &str) -> bool {
    if path.is_empty()
        || !path.starts_with('/')
        || path.contains('?')
        || path.contains('#')
        || path.contains("..")
        || path.contains('\\')
        || path.to_ascii_lowercase().contains("%2f")
        || path.to_ascii_lowercase().contains("%5c")
    {
        return false;
    }
    match (method.as_str(), path) {
        ("POST", "/pair")
        | ("GET", "/status")
        | ("GET", "/activity")
        | ("GET", "/live")
        | ("POST", "/power")
        | ("DELETE", "/power")
        | ("POST", "/camera")
        | ("GET", "/photos") => true,
        ("GET", p) | ("DELETE", p) => {
            if let Some(id) = p.strip_prefix("/photos/") {
                is_valid_photo_id(id)
            } else {
                false
            }
        }
        _ => false,
    }
}

fn error_tunnel_response(id: String, status: u16, code: &str, message: &str) -> TunnelResponse {
    TunnelResponse {
        kind: "http_response",
        id,
        status,
        headers: HashMap::from([
            ("content-type".to_string(), "application/json".to_string()),
            ("x-content-type-options".to_string(), "nosniff".to_string()),
            ("cache-control".to_string(), "no-store".to_string()),
        ]),
        body_b64: base64::engine::general_purpose::STANDARD.encode(
            serde_json::json!({ "code": code, "message": message }).to_string(),
        ),
    }
}

async fn dispatch_local(router: Router, t: IncomingMessage) -> TunnelResponse {
    let method = match t.method.as_str() {
        "GET" => Method::GET,
        "POST" => Method::POST,
        "DELETE" => Method::DELETE,
        _ => {
            return error_tunnel_response(t.id, 405, "METHOD_NOT_ALLOWED", "method not allowed");
        }
    };
    if !is_allowed_tunnel_route(&method, &t.path) {
        return error_tunnel_response(t.id, 404, "ROUTE_NOT_ALLOWED", "route not allowed via relay");
    }

    let body_bytes = if t.body_b64.trim().is_empty() {
        Vec::new()
    } else {
        match base64::engine::general_purpose::STANDARD.decode(t.body_b64.trim()) {
            Ok(b) if b.len() <= MAX_INBOUND_BODY_BYTES => b,
            Ok(_) => {
                return error_tunnel_response(t.id, 413, "BODY_TOO_LARGE", "request body exceeded limit");
            }
            Err(_) => {
                return error_tunnel_response(t.id, 400, "INVALID_BASE64", "invalid base64 request body");
            }
        }
    };

    let mut is_relay_auth_only = false;
    let mut builder = Request::builder().method(method.clone()).uri(&t.path);
    for (k, v) in &t.headers {
        let lower = k.to_ascii_lowercase();
        if lower == "x-relay-auth-only" && v.trim() == "1" && method == Method::GET && t.path == "/live"
        {
            is_relay_auth_only = true;
            continue;
        }
        if !ALLOWED_REQ_HEADERS.contains(&lower.as_str()) {
            continue;
        }
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(lower.as_bytes()),
            HeaderValue::from_str(v),
        ) {
            builder = builder.header(name, val);
        }
    }

    // Attach trusted Axum extensions directly — never rely on caller headers (`SEC-17`).
    builder = builder.extension(ViaRelay(true));
    if is_relay_auth_only {
        builder = builder.extension(RelayAuthOnly(true));
    }

    let req = match builder.body(Body::from(body_bytes)) {
        Ok(r) => r,
        Err(_) => {
            return error_tunnel_response(t.id, 400, "BAD_REQUEST", "malformed relayed request");
        }
    };

    let resp = match router.oneshot(req).await {
        Ok(r) => r,
        Err(never) => match never {},
    };

    let status = resp.status().as_u16();
    let mut headers = HashMap::new();
    for (name, val) in resp.headers() {
        let lower = name.as_str().to_ascii_lowercase();
        if !ALLOWED_RESP_HEADERS.contains(&lower.as_str()) {
            continue;
        }
        if let Ok(v) = val.to_str() {
            headers.insert(lower, v.to_string());
        }
    }
    headers
        .entry("x-content-type-options".to_string())
        .or_insert_with(|| "nosniff".to_string());
    headers
        .entry("cache-control".to_string())
        .or_insert_with(|| "no-store".to_string());

    let limited = http_body_util::Limited::new(resp.into_body(), MAX_OUTBOUND_BODY_BYTES);
    let bytes = match limited.collect().await {
        Ok(c) => c.to_bytes(),
        Err(_) => {
            return error_tunnel_response(
                t.id,
                502,
                "RESPONSE_TOO_LARGE",
                "response exceeded relay limit",
            );
        }
    };

    TunnelResponse {
        kind: "http_response",
        id: t.id,
        status,
        headers,
        body_b64: base64::engine::general_purpose::STANDARD.encode(bytes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_schedule_is_1_2_5_10() {
        assert_eq!(backoff_secs_for_attempt(0), 1);
        assert_eq!(backoff_secs_for_attempt(1), 2);
        assert_eq!(backoff_secs_for_attempt(2), 5);
        assert_eq!(backoff_secs_for_attempt(3), 10);
        assert_eq!(backoff_secs_for_attempt(9), 10);
    }

    #[test]
    fn strict_relay_url_validation_rejects_downgrade_ssrf_and_junk() {
        assert!(validate_relay_url("https://relay.example.workers.dev", false).is_ok());
        assert!(validate_relay_url("https://relay.example.workers.dev/", false).is_ok());

        for bad in [
            "",
            "http://relay.example.workers.dev",
            "HTTP://relay.example.workers.dev",
            "ws://relay.example.workers.dev",
            "wss://relay.example.workers.dev",
            "https://user:pass@relay.example.workers.dev",
            "https://relay.example.workers.dev#frag",
            "https://relay.example.workers.dev?a=1",
            "https://relay.example.workers.dev/subpath",
            "https://127.0.0.1:8443",
            "https://localhost",
            "https://10.0.0.5",
            "https://172.16.0.1",
            "https://192.168.1.1",
            "https://169.254.169.254",
            "https://[::1]",
            "https://[fe80::1]",
            "https://[fd00::1]",
        ] {
            assert!(
                validate_relay_url(bad, false).is_err(),
                "expected rejection for relay URL: {bad}"
            );
        }
    }

    #[test]
    fn probe_request_uses_get_relay_probe_and_never_upgrades() {
        let room = generate_room_id();
        let req_bytes =
            build_probe_http_request("relay.example.workers.dev", "tok1234567890", Some(&room))
                .unwrap();
        let req = String::from_utf8(req_bytes).unwrap();
        assert!(req.starts_with("GET /relay/probe HTTP/1.1\r\n"));
        assert!(req.contains("X-Relay-Token: tok1234567890\r\n"));
        assert!(req.contains(&format!("X-Relay-Room: {room}\r\n")));
        assert!(!req.to_ascii_lowercase().contains("upgrade:"));
        assert!(!req.contains("/relay/agent"));
        assert!(build_probe_http_request("relay.example.workers.dev", "   ", None).is_err());
        assert!(build_probe_http_request("relay.example.workers.dev", "tok", Some("bad room!")).is_err());
    }

    #[test]
    fn route_allowlist_blocks_traversal_and_unknown_paths() {
        assert!(is_allowed_tunnel_route(&Method::POST, "/pair"));
        assert!(is_allowed_tunnel_route(&Method::DELETE, "/power"));
        assert!(is_allowed_tunnel_route(&Method::GET, "/photos/ph-0123abcd"));
        assert!(!is_allowed_tunnel_route(&Method::GET, "/relay/agent"));
        assert!(!is_allowed_tunnel_route(&Method::GET, "/status?x=1"));
        assert!(!is_allowed_tunnel_route(&Method::GET, "/photos/..%2fsecret"));
        assert!(!is_allowed_tunnel_route(&Method::DELETE, "/status"));
    }
}
