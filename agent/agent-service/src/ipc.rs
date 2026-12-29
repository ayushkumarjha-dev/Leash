//! Authenticated loopback-only IPC server (`127.0.0.1:8444`) connecting
//! `agent-service` to the signed-in `agent-helper` tray window.
//!
//! Hardening (`SEC-02`, `SEC-04`, `SEC-05`, `SEC-08`, `SEC-09`, `SEC-10`, `SEC-18`,
//! `SEC-22`, `SEC-24`, `SEC-25`, `SEC-42`, `SEC-43`, `SEC-45`, `SEC-50`):
//! - Enforces `Host` allowlist (`127.0.0.1:<port>` / `localhost:<port>`) and rejects any `Origin`.
//! - Uses `subtle::ConstantTimeEq` for `X-Helper-Token` and `X-Unlock-Token`.
//! - Attaches `X-Content-Type-Options: nosniff` and `Cache-Control: no-store` on all responses.
//! - Route-scoped body limits (16 KiB JSON default, 8 MiB upload only), concurrency cap, timeout.
//! - Server-side PIN unlock session token (`X-Unlock-Token`, 15 min sliding TTL, cleared on lock/pause/unpair/stop).
//! - Fail-closed (`500`) on DB errors in `has_active_device()` / `has_pin_checked()`.
//! - `POST /internal/unpair` revokes phone, rotates `telemetry_key`, drops WS, clears unlock tokens.
//! - `POST /internal/lock/ack` records workstation lock acknowledgement and clears unlock tokens.
//! - Strict `request_id`, source match, `camera_enabled && !paused`, JPEG magic (`FF D8 FF`), and length caps on upload.
//! - Percent-encodes ALL QR query values (`laptopcontrol://pair?...&room=...&ek=...`).

use crate::api::{attach_security_headers, AppState};
use crate::camera_queue::{CaptureOutcome, PendingCapture};
use crate::photos::{is_valid_jpeg, PhotoSource};
use crate::power::ScheduledPower;
use crate::relay::{generate_room_id, is_valid_room_id, probe_relay, RelayConfig, RelayManager};
use crate::store::{is_valid_six_digit_pin, sanitize_log_text, ActivityEntry, PairedDevice};
use crate::telemetry::TelemetrySample;
use crate::win_security;
use anyhow::{Context, Result};
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::net::IpAddr;
use std::path::Path as FsPath;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;
use zeroize::Zeroizing;

pub const DEFAULT_IPC_PORT: u16 = 8444;
pub const IPC_JSON_BODY_LIMIT: usize = 16 * 1024;
pub const IPC_UPLOAD_BODY_LIMIT: usize = 8 * 1024 * 1024;
const UNLOCK_TTL: Duration = Duration::from_secs(15 * 60);
const MAX_UNLOCK_SESSIONS: usize = 16;
const MAX_CONCURRENT_IPC: usize = 32;
const IPC_TIMEOUT: Duration = Duration::from_secs(15);

/// RFC 3986 unreserved characters (`ALPHA / DIGIT / "-" / "." / "_" / "~"`).
const QUERY_VAL_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

#[derive(Clone, Default)]
pub struct UnlockSessions {
    inner: Arc<Mutex<HashMap<String, Instant>>>,
}

impl UnlockSessions {
    pub fn issue(&self) -> String {
        let mut raw = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut raw);
        let token = hex::encode(raw);
        let now = Instant::now();
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|_, ts| now.duration_since(*ts) < UNLOCK_TTL);
        if guard.len() >= MAX_UNLOCK_SESSIONS {
            if let Some(oldest_key) = guard
                .iter()
                .min_by_key(|(_, ts)| **ts)
                .map(|(k, _)| k.clone())
            {
                guard.remove(&oldest_key);
            }
        }
        guard.insert(token.clone(), now);
        token
    }

    /// Constant-time check over all non-expired sessions; refreshes sliding TTL on match.
    pub fn validate_and_refresh(&self, supplied: &str) -> bool {
        let trimmed = supplied.trim();
        if trimmed.len() != 64 {
            return false;
        }
        let now = Instant::now();
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|_, ts| now.duration_since(*ts) < UNLOCK_TTL);
        let mut matched_key: Option<String> = None;
        let supplied_bytes = trimmed.as_bytes();
        for key in guard.keys() {
            if bool::from(supplied_bytes.ct_eq(key.as_bytes())) {
                matched_key = Some(key.clone());
            }
        }
        if let Some(k) = matched_key {
            guard.insert(k, now);
            true
        } else {
            false
        }
    }

    pub fn clear(&self) {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

#[derive(Clone)]
pub struct IpcState {
    pub app: AppState,
    pub helper_token: Zeroizing<String>,
    pub https_port: u16,
    pub ipc_port: u16,
    pub relay: Option<RelayManager>,
    pub unlock_sessions: UnlockSessions,
    pub concurrency: Arc<Semaphore>,
}

impl IpcState {
    pub fn new(
        app: AppState,
        helper_token: String,
        https_port: u16,
        ipc_port: u16,
        relay: Option<RelayManager>,
    ) -> Self {
        Self {
            app,
            helper_token: Zeroizing::new(helper_token),
            https_port,
            ipc_port,
            relay,
            unlock_sessions: UnlockSessions::default(),
            concurrency: Arc::new(Semaphore::new(MAX_CONCURRENT_IPC)),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct HelperDeviceView {
    pub device_id: String,
    pub device_name: String,
    pub device_model: String,
    pub paired_at: i64,
    pub last_seen: i64,
    pub key_preview: String,
}

impl From<PairedDevice> for HelperDeviceView {
    fn from(d: PairedDevice) -> Self {
        let preview = if d.public_key_spki_b64.len() > 14 {
            format!(
                "{}…{}",
                &d.public_key_spki_b64[..6],
                &d.public_key_spki_b64[d.public_key_spki_b64.len() - 6..]
            )
        } else {
            d.public_key_spki_b64
        };
        Self {
            device_id: d.device_id,
            device_name: d.device_name,
            device_model: d.device_model,
            paired_at: d.paired_at,
            last_seen: d.last_seen,
            key_preview: preview,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct HelperStateResponse {
    pub laptop_name: String,
    pub cert_fingerprint: String,
    pub https_port: u16,
    pub local_address: String,
    pub tailscale_address: Option<String>,
    pub relay_url: Option<String>,
    pub room_id: Option<String>,
    pub relay_status: String,
    pub relay_error: Option<String>,
    pub connection_type: String,
    pub terms_accepted: bool,
    pub pin_set: bool,
    pub setup_complete: bool,
    pub pin_failed_attempts: u32,
    pub pin_locked_until: i64,
    pub paused: bool,
    pub camera_enabled: bool,
    pub mdns_enabled: bool,
    pub unlocked: bool,
    pub qr_payload: String,
    pub qr_expires_at: i64,
    pub paired_devices: Vec<HelperDeviceView>,
    pub scheduled_power: Option<ScheduledPower>,
    pub recent_activity: Vec<ActivityEntry>,
    pub telemetry: TelemetrySample,
}

#[derive(Debug, Deserialize)]
pub struct SetupRelayAndPinRequest {
    pub relay_url: String,
    pub relay_token: String,
    pub pin: String,
}

#[derive(Debug, Deserialize)]
pub struct VerifyPinRequest {
    pub pin: String,
}

#[derive(Debug, Serialize)]
pub struct RefreshPairingResponse {
    pub qr_payload: String,
    pub qr_expires_at: i64,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSettingsRequest {
    pub paused: Option<bool>,
    pub camera_enabled: Option<bool>,
    pub mdns_enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UploadPhotoRequest {
    pub request_id: Option<String>,
    pub source: PhotoSource,
    pub note: String,
    pub notice_shown: bool,
    pub image_base64: String,
}

#[derive(Debug, Deserialize)]
pub struct CameraFailedRequest {
    pub request_id: String,
    pub reason: String,
}

#[derive(Debug, Deserialize, Default)]
pub struct LockAckRequest {
    #[serde(default = "default_true")]
    pub locked: bool,
    #[serde(default)]
    pub error: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Serialize)]
pub struct PendingCaptureResponse {
    pub job: Option<PendingCapture>,
    pub lock_screen: bool,
}

/// Generates a fresh per-run 256-bit helper token and writes it to `<data_dir>/helper.token`
/// with a protected DACL granting `SY:F`, `BA:F`, and `IU:R` (`SEC-04`).
pub fn create_helper_token(data_dir: &FsPath, enforce_dacl: bool) -> Result<Zeroizing<String>> {
    fs::create_dir_all(data_dir)
        .with_context(|| format!("failed to create data dir {}", data_dir.display()))?;
    let mut raw = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut raw);
    let token = Zeroizing::new(hex::encode(raw));
    let token_path = data_dir.join("helper.token");
    win_security::write_atomic(&token_path, token.as_bytes())
        .with_context(|| format!("failed to write {}", token_path.display()))?;
    if let Err(err) = win_security::harden_helper_token_dacl(&token_path) {
        if enforce_dacl {
            return Err(err).context("failed to apply protected DACL to helper.token");
        }
        tracing::warn!("Could not tighten helper.token DACL (non-service mode): {err}");
    }
    Ok(token)
}

/// Formats the canonical QR payload with ALL query values percent-encoded (`SEC-02`, `SEC-43`).
#[allow(clippy::too_many_arguments)]
pub fn format_qr_payload(
    host_ip: &str,
    port: u16,
    cert_fingerprint: &str,
    token: &str,
    laptop_name: &str,
    relay_url: Option<&str>,
    room_id: Option<&str>,
    e2ee_pub_b64url: &str,
) -> String {
    let mut out = format!(
        "laptopcontrol://pair?host={}&port={}&fp={}&token={}&name={}",
        utf8_percent_encode(host_ip.trim(), QUERY_VAL_SET),
        port,
        utf8_percent_encode(cert_fingerprint.trim(), QUERY_VAL_SET),
        utf8_percent_encode(token.trim(), QUERY_VAL_SET),
        utf8_percent_encode(laptop_name.trim(), QUERY_VAL_SET),
    );
    if let Some(r) = relay_url.map(str::trim).filter(|s| !s.is_empty()) {
        out.push_str("&relay=");
        out.push_str(&utf8_percent_encode(r, QUERY_VAL_SET).to_string());
    }
    if let Some(room) = room_id.map(str::trim).filter(|s| !s.is_empty()) {
        out.push_str("&room=");
        out.push_str(&utf8_percent_encode(room, QUERY_VAL_SET).to_string());
    }
    if !e2ee_pub_b64url.trim().is_empty() {
        out.push_str("&ek=");
        out.push_str(&utf8_percent_encode(e2ee_pub_b64url.trim(), QUERY_VAL_SET).to_string());
    }
    out
}

pub fn build_ipc_router(state: IpcState) -> Router {
    let json_routes = Router::new()
        .route("/internal/state", get(get_helper_state))
        .route("/internal/setup/terms", post(accept_terms))
        .route("/internal/setup/relay-and-pin", post(setup_relay_and_pin))
        .route("/internal/pin/verify", post(verify_pin))
        .route("/internal/pairing/refresh", post(refresh_pairing))
        .route("/internal/unpair", post(unpair_device))
        .route("/internal/devices/:id/revoke", post(revoke_device))
        .route("/internal/settings", post(update_settings))
        .route("/internal/relay", post(update_relay))
        .route("/internal/camera/pending", get(get_pending_capture))
        .route("/internal/camera/failed", post(report_camera_failure))
        .route("/internal/lock/ack", post(lock_ack))
        .layer(DefaultBodyLimit::max(IPC_JSON_BODY_LIMIT));

    let upload_route = Router::new()
        .route("/internal/camera/upload", post(upload_captured_photo))
        .layer(DefaultBodyLimit::max(IPC_UPLOAD_BODY_LIMIT));

    Router::new()
        .merge(json_routes)
        .merge(upload_route)
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            ipc_security_middleware,
        ))
        .with_state(state)
}

fn is_allowed_host(host: &str, ipc_port: u16) -> bool {
    let expected_ip = format!("127.0.0.1:{ipc_port}");
    let expected_localhost = format!("localhost:{ipc_port}");
    host.eq_ignore_ascii_case(&expected_ip) || host.eq_ignore_ascii_case(&expected_localhost)
}

fn ipc_err(status: StatusCode, code: &'static str, message: impl Into<String>) -> Response {
    let mut resp = (
        status,
        Json(serde_json::json!({
            "code": code,
            "message": message.into()
        })),
    )
        .into_response();
    attach_security_headers(resp.headers_mut());
    resp
}

async fn ipc_security_middleware(
    State(state): State<IpcState>,
    req: Request,
    next: Next,
) -> Response {
    let _permit = match state.concurrency.clone().try_acquire_owned() {
        Ok(p) => p,
        Err(_) => return ipc_err(StatusCode::SERVICE_UNAVAILABLE, "SERVER_BUSY", "IPC server busy"),
    };

    let headers: &HeaderMap = req.headers();

    // 1. Strict loopback Host allowlist (blocks DNS rebinding, `SEC-43`).
    let host = headers
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    if !is_allowed_host(host, state.ipc_port) {
        return ipc_err(
            StatusCode::FORBIDDEN,
            "INVALID_HOST",
            "Host header must match loopback IPC address",
        );
    }

    // 2. Reject any Origin header (blocks cross-origin browser requests, `SEC-43`).
    if headers.contains_key(axum::http::header::ORIGIN) {
        return ipc_err(
            StatusCode::FORBIDDEN,
            "ORIGIN_FORBIDDEN",
            "Origin header is not allowed on loopback IPC",
        );
    }

    // 3. Constant-time X-Helper-Token check via `subtle::ConstantTimeEq`.
    let supplied = headers
        .get("x-helper-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    let expected = state.helper_token.as_bytes();
    if supplied.len() != expected.len() || !bool::from(supplied.as_bytes().ct_eq(expected)) {
        return ipc_err(
            StatusCode::UNAUTHORIZED,
            "HELPER_AUTH_REQUIRED",
            "invalid or missing X-Helper-Token header",
        );
    }

    let mut resp = match tokio::time::timeout(IPC_TIMEOUT, next.run(req)).await {
        Ok(r) => r,
        Err(_) => ipc_err(StatusCode::REQUEST_TIMEOUT, "TIMEOUT", "IPC request timed out"),
    };
    attach_security_headers(resp.headers_mut());
    resp
}

fn has_valid_unlock(state: &IpcState, headers: &HeaderMap) -> bool {
    let tok = headers
        .get("x-unlock-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    state.unlock_sessions.validate_and_refresh(tok)
}

/// Checks `has_pin_checked()` fail-closed (`500`) and enforces `X-Unlock-Token` when a PIN exists.
fn require_unlock_if_pin_set(state: &IpcState, headers: &HeaderMap) -> Result<(), Response> {
    let has_pin = state
        .app
        .store
        .has_pin_checked()
        .map_err(|_| ipc_err(StatusCode::INTERNAL_SERVER_ERROR, "DB_ERROR", "failed to check PIN state"))?;
    if !has_pin {
        return Ok(());
    }
    if has_valid_unlock(state, headers) {
        Ok(())
    } else {
        Err(ipc_err(
            StatusCode::UNAUTHORIZED,
            "UNLOCK_REQUIRED",
            "valid X-Unlock-Token is required for this action",
        ))
    }
}

fn check_not_paired_fail_closed(state: &IpcState, msg: &str) -> Result<(), Response> {
    let has_device = state
        .app
        .store
        .has_active_device()
        .map_err(|_| ipc_err(StatusCode::INTERNAL_SERVER_ERROR, "DB_ERROR", "failed to verify pairing state"))?;
    if has_device {
        Err(ipc_err(StatusCode::CONFLICT, "ALREADY_PAIRED", msg))
    } else {
        Ok(())
    }
}

async fn accept_terms(State(state): State<IpcState>, headers: HeaderMap) -> Response {
    if let Err(r) = check_not_paired_fail_closed(
        &state,
        "Terms are locked because a phone is already paired.",
    ) {
        return r;
    }
    if let Err(r) = require_unlock_if_pin_set(&state, &headers) {
        return r;
    }
    match state.app.store.set_setting_str("terms_accepted", "1") {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "accepted": true }))).into_response(),
        Err(_) => ipc_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            "failed to save terms acceptance",
        ),
    }
}

async fn setup_relay_and_pin(
    State(state): State<IpcState>,
    Json(req): Json<SetupRelayAndPinRequest>,
) -> Response {
    // Only permitted during initial setup (`!has_pin && !has_active_device`), fail closed on DB error (`SEC-09`).
    if let Err(r) = check_not_paired_fail_closed(
        &state,
        "Setup is locked because a phone is already paired.",
    ) {
        return r;
    }
    match state.app.store.has_pin_checked() {
        Ok(true) => {
            return ipc_err(
                StatusCode::FORBIDDEN,
                "PIN_ALREADY_SET",
                "PIN is already configured and cannot be overwritten via initial setup.",
            );
        }
        Ok(false) => {}
        Err(_) => {
            return ipc_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "DB_ERROR",
                "failed to verify PIN state",
            );
        }
    }

    let pin = Zeroizing::new(req.pin);
    if !is_valid_six_digit_pin(&pin) {
        return ipc_err(
            StatusCode::BAD_REQUEST,
            "INVALID_PIN",
            "PIN must be exactly 6 digits.",
        );
    }

    let url = req.relay_url.trim();
    let tok = Zeroizing::new(req.relay_token.trim().to_string());
    let allow_local = cfg!(test)
        || std::env::var("LAPTOPCONTROL_ALLOW_LOCAL_RELAY")
            .map(|v| v == "1")
            .unwrap_or(false);
    let (_, clean_url) = match crate::relay::validate_relay_url(url, allow_local) {
        Ok(u) => u,
        Err(msg) => return ipc_err(StatusCode::BAD_REQUEST, "INVALID_RELAY_URL", msg),
    };
    if let Err(msg) = crate::relay::validate_relay_token(&tok) {
        return ipc_err(StatusCode::BAD_REQUEST, "INVALID_RELAY_TOKEN", msg);
    }

    let room_id = generate_room_id();

    // Non-evicting HTTPS GET /relay/probe before persisting anything (`SEC-01`).
    if let Err(reason) = probe_relay(&clean_url, &tok, Some(&room_id)).await {
        return ipc_err(StatusCode::BAD_GATEWAY, "RELAY_CHECK_FAILED", reason);
    }

    if let Some(relay) = &state.relay {
        if let Err(_) = relay.save_and_connect(RelayConfig {
            relay_url: clean_url.clone(),
            relay_token: tok.to_string(),
            room_id: room_id.clone(),
        }) {
            return ipc_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "RELAY_SAVE_FAILED",
                "failed to persist relay configuration",
            );
        }
    }

    if let Err(_) = state.app.store.set_pin(&pin) {
        return ipc_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "PIN_SAVE_FAILED",
            "failed to save PIN",
        );
    }

    let _ = state.app.store.create_pairing_token();
    let _ = state
        .app
        .store
        .log_activity("Cloud relay verified & PIN set", &clean_url, false);

    let unlock_token = state.unlock_sessions.issue();
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "ok": true,
            "unlock_token": unlock_token,
            "room_id": room_id
        })),
    )
        .into_response()
}

async fn verify_pin(
    State(state): State<IpcState>,
    Json(req): Json<VerifyPinRequest>,
) -> Response {
    let pin = Zeroizing::new(req.pin);
    if !is_valid_six_digit_pin(&pin) {
        return ipc_err(
            StatusCode::BAD_REQUEST,
            "INVALID_PIN",
            "PIN must be exactly 6 digits.",
        );
    }
    match state.app.store.verify_pin(&pin) {
        Ok(mut res) => {
            let status = if res.ok {
                res.unlock_token = Some(state.unlock_sessions.issue());
                StatusCode::OK
            } else if res.retry_after_secs > 0 && res.locked_until_unix > 0 {
                StatusCode::TOO_MANY_REQUESTS
            } else {
                StatusCode::UNAUTHORIZED
            };
            (status, Json(res)).into_response()
        }
        Err(err) => ipc_err(StatusCode::BAD_REQUEST, "PIN_ERROR", err.to_string()),
    }
}

async fn get_helper_state(State(state): State<IpcState>, headers: HeaderMap) -> Response {
    let has_device = match state.app.store.has_active_device() {
        Ok(v) => v,
        Err(_) => {
            return ipc_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "DB_ERROR",
                "failed to verify pairing state",
            );
        }
    };
    let pin_set = match state.app.store.has_pin_checked() {
        Ok(v) => v,
        Err(_) => {
            return ipc_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "DB_ERROR",
                "failed to verify PIN state",
            );
        }
    };

    let unlocked = !pin_set || has_valid_unlock(&state, &headers);
    let (local_ip, tailscale_ip) = detect_addresses_async().await;
    let relay_url = state.relay.as_ref().and_then(|r| r.current_url());
    let room_id = state.relay.as_ref().and_then(|r| r.current_room_id());

    // Redact pairing QR payload & room ID unless unlocked (or no PIN set yet) (`SEC-09`).
    let (qr_payload, qr_expires_at, visible_room_id) = if has_device || !unlocked {
        (String::new(), 0, None)
    } else {
        let (token, expires_at) = match state.app.store.active_pairing_token() {
            Ok(Some(pair)) => pair,
            _ => match state.app.store.create_pairing_token() {
                Ok(pair) => pair,
                Err(_) => {
                    return ipc_err(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "INTERNAL_ERROR",
                        "failed to load or generate pairing token",
                    );
                }
            },
        };
        let payload = format_qr_payload(
            &local_ip,
            state.https_port,
            &state.app.cert_fingerprint,
            &token,
            &state.app.laptop_name,
            relay_url.as_deref(),
            room_id.as_deref(),
            state.app.e2ee.public_key_b64url(),
        );
        (payload, expires_at, room_id)
    };

    let paired_devices = state
        .app
        .store
        .list_devices()
        .unwrap_or_default()
        .into_iter()
        .map(HelperDeviceView::from)
        .collect();
    let recent_activity = state.app.store.list_recent_activity(12).unwrap_or_default();
    let relay_snap = state
        .relay
        .as_ref()
        .map(|r| r.status())
        .unwrap_or_else(|| crate::relay::RelayStatusSnapshot {
            state: "idle".to_string(),
            error: None,
        });
    let (pin_failed_attempts, pin_locked_until) = state.app.store.pin_lockout_state();

    let resp = HelperStateResponse {
        laptop_name: state.app.laptop_name.clone(),
        cert_fingerprint: state.app.cert_fingerprint.clone(),
        https_port: state.https_port,
        local_address: format!("{local_ip}:{}", state.https_port),
        tailscale_address: tailscale_ip.map(|ip| format!("{ip}:{}", state.https_port)),
        relay_url,
        room_id: visible_room_id,
        relay_status: relay_snap.state,
        relay_error: relay_snap.error,
        connection_type: state.app.connection_type(),
        terms_accepted: state.app.store.terms_accepted(),
        pin_set,
        setup_complete: state.app.store.setup_complete(),
        pin_failed_attempts,
        pin_locked_until,
        paused: state.app.is_paused(),
        camera_enabled: state.app.is_camera_enabled(),
        mdns_enabled: state.app.is_mdns_enabled(),
        unlocked,
        qr_payload,
        qr_expires_at,
        paired_devices,
        scheduled_power: state.app.power.current_scheduled(),
        recent_activity,
        telemetry: state.app.telemetry.latest(),
    };
    (StatusCode::OK, Json(resp)).into_response()
}

async fn refresh_pairing(State(state): State<IpcState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_unlock_if_pin_set(&state, &headers) {
        return r;
    }
    if let Err(r) = check_not_paired_fail_closed(
        &state,
        "This laptop is already paired with one phone. Unpair from the Windows app first.",
    ) {
        return r;
    }
    match state.app.store.create_pairing_token() {
        Ok((token, expires_at)) => {
            let (local_ip, _) = detect_addresses_async().await;
            let relay_url = state.relay.as_ref().and_then(|r| r.current_url());
            let room_id = state.relay.as_ref().and_then(|r| r.current_room_id());
            let _ = state.app.store.log_activity(
                "Pairing QR rotated",
                "One-time code valid for 60 seconds",
                false,
            );
            (
                StatusCode::OK,
                Json(RefreshPairingResponse {
                    qr_payload: format_qr_payload(
                        &local_ip,
                        state.https_port,
                        &state.app.cert_fingerprint,
                        &token,
                        &state.app.laptop_name,
                        relay_url.as_deref(),
                        room_id.as_deref(),
                        state.app.e2ee.public_key_b64url(),
                    ),
                    qr_expires_at: expires_at,
                }),
            )
                .into_response()
        }
        Err(_) => ipc_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            "failed to create pairing token",
        ),
    }
}

/// Emergency PIN-authenticated unpair/revocation endpoint (`SEC-18`).
/// Revokes active devices, rotates `telemetry_key`, disconnects `/live` WS sockets,
/// cancels pending power/lock/camera jobs, and clears unlock tokens.
async fn unpair_device(State(state): State<IpcState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_unlock_if_pin_set(&state, &headers) {
        return r;
    }
    let revoked_count = match state.app.store.revoke_all_active_devices() {
        Ok(n) => n,
        Err(_) => {
            return ipc_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "DB_ERROR",
                "failed to revoke paired phone",
            );
        }
    };
    if let Err(_) = state.app.e2ee.rotate_telemetry_key() {
        return ipc_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "KEY_ROTATE_FAILED",
            "device revoked, but failed to rotate telemetry key",
        );
    }
    state.app.power.cancel();
    state.app.power.clear_pending_helper_lock();
    state.app.camera_queue.clear_all();
    state.app.disconnect_all_live_clients();
    state.unlock_sessions.clear();
    let _ = state.app.store.create_pairing_token();
    let _ = state.app.store.log_activity(
        "Phone unpaired",
        &format!("Revoked {revoked_count} device(s) and rotated telemetry key"),
        true,
    );
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "ok": true,
            "revoked_count": revoked_count
        })),
    )
        .into_response()
}

async fn revoke_device(
    State(_state): State<IpcState>,
    Path(_device_id): Path<String>,
) -> Response {
    ipc_err(
        StatusCode::FORBIDDEN,
        "ONE_PHONE_ONLY",
        "Use PIN-authenticated POST /internal/unpair to revoke the paired phone.",
    )
}

async fn update_settings(
    State(state): State<IpcState>,
    headers: HeaderMap,
    Json(req): Json<UpdateSettingsRequest>,
) -> Response {
    if let Err(r) = require_unlock_if_pin_set(&state, &headers) {
        return r;
    }

    if let Some(paused) = req.paused {
        state.app.set_paused(paused);
        let _ = state.app.store.save_setting("paused", paused);
        if paused {
            state.app.power.cancel();
            state.app.power.clear_pending_helper_lock();
            state.app.camera_queue.clear_all();
            state.app.disconnect_all_live_clients();
            state.unlock_sessions.clear();
        }
        let title = if paused {
            "Remote access paused"
        } else {
            "Remote access resumed"
        };
        let _ = state
            .app
            .store
            .log_activity(title, "Updated from Windows tray window", paused);
    }

    if let Some(camera_enabled) = req.camera_enabled {
        state.app.set_camera_enabled(camera_enabled);
        let _ = state
            .app
            .store
            .save_setting("camera_enabled", camera_enabled);
        if !camera_enabled {
            state.app.camera_queue.clear_all();
        }
        let title = if camera_enabled {
            "Camera capture enabled"
        } else {
            "Camera capture disabled"
        };
        let _ = state
            .app
            .store
            .log_activity(title, "Updated from Windows tray window", !camera_enabled);
    }

    if let Some(mdns_enabled) = req.mdns_enabled {
        state.app.set_mdns_enabled(mdns_enabled);
        let _ = state.app.store.save_setting("mdns_enabled", mdns_enabled);
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "paused": state.app.is_paused(),
            "camera_enabled": state.app.is_camera_enabled(),
            "mdns_enabled": state.app.is_mdns_enabled()
        })),
    )
        .into_response()
}

async fn get_pending_capture(State(state): State<IpcState>) -> Response {
    let job = if state.app.is_camera_enabled() && !state.app.is_paused() {
        state.app.camera_queue.take_next()
    } else {
        None
    };
    let lock_screen = if !state.app.is_paused() {
        state.app.power.take_pending_helper_lock()
    } else {
        false
    };
    (
        StatusCode::OK,
        Json(PendingCaptureResponse { job, lock_screen }),
    )
        .into_response()
}

async fn lock_ack(
    State(state): State<IpcState>,
    body: Option<Json<LockAckRequest>>,
) -> Response {
    let req = body.map(|b| b.0).unwrap_or_default();
    let safe_err = req.error.map(|e| sanitize_log_text(&e, 200));
    state.app.power.record_lock_ack(req.locked, safe_err.clone());
    if req.locked {
        state.unlock_sessions.clear();
        let _ = state
            .app
            .store
            .log_activity("Workstation locked", "Confirmed by Windows tray helper", false);
    } else {
        let _ = state.app.store.log_activity(
            "Workstation lock failed",
            safe_err.as_deref().unwrap_or("Helper reported lock failure"),
            true,
        );
    }
    (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response()
}

async fn upload_captured_photo(
    State(state): State<IpcState>,
    Json(req): Json<UploadPhotoRequest>,
) -> Response {
    if state.app.is_paused() {
        return ipc_err(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "cannot upload photo while remote access is paused",
        );
    }
    if !state.app.is_camera_enabled() {
        return ipc_err(
            StatusCode::FORBIDDEN,
            "CAMERA_DISABLED",
            "camera capture is disabled",
        );
    }
    let Some(req_id) = req
        .request_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return ipc_err(
            StatusCode::BAD_REQUEST,
            "REQUEST_ID_REQUIRED",
            "upload must reference an active pending request_id",
        );
    };
    let Some(expected_source) = state.app.camera_queue.pending_source(req_id) else {
        return ipc_err(
            StatusCode::NOT_FOUND,
            "UNKNOWN_REQUEST_ID",
            "no active pending capture matches request_id",
        );
    };
    if expected_source != req.source {
        return ipc_err(
            StatusCode::BAD_REQUEST,
            "SOURCE_MISMATCH",
            "upload source does not match pending capture request",
        );
    }
    let safe_note = sanitize_log_text(&req.note, 200);
    if req.note.len() > 400 {
        return ipc_err(StatusCode::BAD_REQUEST, "NOTE_TOO_LONG", "note exceeds maximum length");
    }

    let bytes = match base64::engine::general_purpose::STANDARD.decode(req.image_base64.trim()) {
        Ok(b) if !b.is_empty() && b.len() <= 5 * 1024 * 1024 => b,
        _ => {
            return ipc_err(
                StatusCode::BAD_REQUEST,
                "INVALID_IMAGE",
                "image_base64 must decode to 1 B..=5 MB",
            );
        }
    };
    if !is_valid_jpeg(&bytes) {
        return ipc_err(
            StatusCode::BAD_REQUEST,
            "INVALID_JPEG",
            "uploaded image must be a valid JPEG (FF D8 FF)",
        );
    }

    match state
        .app
        .photos
        .save_photo(req.source, &bytes, &safe_note, req.notice_shown)
    {
        Ok(Some(meta)) => {
            let title = if req.source == PhotoSource::WrongPassword {
                "Wrong password photo captured"
            } else {
                "Manual photo captured"
            };
            let notice_label = if req.notice_shown {
                "Notice shown on laptop"
            } else {
                "Notice NOT confirmed on laptop"
            };
            let _ = state.app.store.log_activity(
                title,
                &format!("{safe_note} · {notice_label} (encrypted)"),
                req.source == PhotoSource::WrongPassword || !req.notice_shown,
            );
            state.app.camera_queue.complete(
                req_id,
                CaptureOutcome::Uploaded {
                    photo_id: meta.id.clone(),
                    notice_shown: req.notice_shown,
                },
            );
            (StatusCode::OK, Json(serde_json::json!({ "photo": meta }))).into_response()
        }
        Ok(None) => {
            state.app.camera_queue.complete(
                req_id,
                CaptureOutcome::Failed {
                    reason: "skipped due to wrong-password cooldown".to_string(),
                },
            );
            (
                StatusCode::OK,
                Json(serde_json::json!({ "skipped": true, "reason": "cooldown" })),
            )
                .into_response()
        }
        Err(_) => {
            state.app.camera_queue.complete(
                req_id,
                CaptureOutcome::Failed {
                    reason: "failed to encrypt photo on laptop".to_string(),
                },
            );
            ipc_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                "failed to encrypt photo",
            )
        }
    }
}

async fn report_camera_failure(
    State(state): State<IpcState>,
    Json(req): Json<CameraFailedRequest>,
) -> Response {
    let req_id = req.request_id.trim();
    if state.app.camera_queue.pending_source(req_id).is_none() {
        return ipc_err(
            StatusCode::NOT_FOUND,
            "UNKNOWN_REQUEST_ID",
            "no active pending capture matches request_id",
        );
    }
    let safe_reason = sanitize_log_text(&req.reason, 300);
    let _ = state
        .app
        .store
        .log_activity("Camera capture failed", &safe_reason, true);
    state.app.camera_queue.complete(
        req_id,
        CaptureOutcome::Failed {
            reason: safe_reason,
        },
    );
    (StatusCode::OK, Json(serde_json::json!({ "recorded": true }))).into_response()
}

async fn update_relay(
    State(state): State<IpcState>,
    headers: HeaderMap,
    Json(cfg): Json<RelayConfig>,
) -> Response {
    if let Err(r) = require_unlock_if_pin_set(&state, &headers) {
        return r;
    }
    if let Err(r) = check_not_paired_fail_closed(
        &state,
        "Relay settings are locked after pairing. Unpair first to change relay settings.",
    ) {
        return r;
    }
    let Some(relay) = &state.relay else {
        return ipc_err(
            StatusCode::SERVICE_UNAVAILABLE,
            "RELAY_UNAVAILABLE",
            "relay manager not initialized",
        );
    };

    if !cfg.relay_url.trim().is_empty() {
        let allow_local = cfg!(test)
            || std::env::var("LAPTOPCONTROL_ALLOW_LOCAL_RELAY")
                .map(|v| v == "1")
                .unwrap_or(false);
        let (_, clean_url) = match crate::relay::validate_relay_url(&cfg.relay_url, allow_local) {
            Ok(u) => u,
            Err(msg) => return ipc_err(StatusCode::BAD_REQUEST, "INVALID_RELAY_URL", msg),
        };
        let clean_tok = match crate::relay::validate_relay_token(&cfg.relay_token) {
            Ok(t) => t,
            Err(msg) => return ipc_err(StatusCode::BAD_REQUEST, "INVALID_RELAY_TOKEN", msg),
        };
        let room_id = if cfg.room_id.trim().is_empty() {
            relay.current_room_id().unwrap_or_else(generate_room_id)
        } else if is_valid_room_id(cfg.room_id.trim()) {
            cfg.room_id.trim().to_string()
        } else {
            return ipc_err(StatusCode::BAD_REQUEST, "INVALID_ROOM_ID", "invalid room_id format");
        };
        if let Err(reason) = probe_relay(&clean_url, &clean_tok, Some(&room_id)).await {
            return ipc_err(StatusCode::BAD_GATEWAY, "RELAY_CHECK_FAILED", reason);
        }
        match relay.save_and_connect(RelayConfig {
            relay_url: clean_url.clone(),
            relay_token: clean_tok.to_string(),
            room_id: room_id.clone(),
        }) {
            Ok(_) => {
                let _ = state
                    .app
                    .store
                    .log_activity("Cloudflare relay updated", &clean_url, false);
                return (
                    StatusCode::OK,
                    Json(serde_json::json!({ "relay_url": clean_url, "room_id": room_id })),
                )
                    .into_response();
            }
            Err(_) => {
                return ipc_err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "RELAY_SAVE_FAILED",
                    "failed to persist relay configuration",
                );
            }
        }
    }

    match relay.save_and_connect(cfg) {
        Ok(_) => {
            let _ = state
                .app
                .store
                .log_activity("Cloudflare relay updated", "Disabled", false);
            (StatusCode::OK, Json(serde_json::json!({ "relay_url": serde_json::Value::Null }))).into_response()
        }
        Err(_) => ipc_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "RELAY_SAVE_FAILED",
            "failed to clear relay configuration",
        ),
    }
}

/// Non-blocking cached LAN IPv4 detection (`SEC-50`).
async fn detect_addresses_async() -> (String, Option<String>) {
    static CACHED: std::sync::OnceLock<Mutex<(Instant, String)>> = std::sync::OnceLock::new();
    let cache = CACHED.get_or_init(|| {
        Mutex::new((
            Instant::now() - Duration::from_secs(60),
            String::new(),
        ))
    });
    {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if guard.0.elapsed() < Duration::from_secs(15) && !guard.1.is_empty() {
            return (guard.1.clone(), None);
        }
    }

    let picked = tokio::task::spawn_blocking(detect_physical_lan_ipv4)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "127.0.0.1".to_string());
    {
        let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        guard.0 = Instant::now();
        guard.1 = picked.clone();
    }
    (picked, None)
}

#[cfg(target_os = "windows")]
fn detect_physical_lan_ipv4() -> Option<String> {
    let ps = win_security::system32_exe(r"WindowsPowerShell\v1.0\powershell.exe").ok()?;
    let script = r#"
Get-NetIPAddress -AddressFamily IPv4 |
  Where-Object {
    $_.IPAddress -notlike '127.*' -and
    $_.IPAddress -notlike '169.254.*' -and
    $_.InterfaceAlias -notmatch 'WARP|Cloudflare|Tailscale|WireGuard|vEthernet|WSL|Hyper-V|VMware|VirtualBox|Loopback|TAP|TUN|Bluetooth|Npcap'
  } |
  Sort-Object @{Expression={if ($_.InterfaceAlias -match 'Wi-Fi|Wireless|Ethernet') {0} else {1}}} |
  Select-Object -First 1 -ExpandProperty IPAddress
"#;
    if let Ok(out) = std::process::Command::new(ps)
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let candidate = text.lines().map(str::trim).find(|l| !l.is_empty());
            if let Some(ip_str) = candidate {
                if let Ok(v4) = ip_str.parse::<std::net::Ipv4Addr>() {
                    if !is_tailscale_ipv4(v4) && !v4.is_loopback() {
                        return Some(v4.to_string());
                    }
                }
            }
        }
    }
    fallback_udp_lan_ipv4()
}

#[cfg(not(target_os = "windows"))]
fn detect_physical_lan_ipv4() -> Option<String> {
    fallback_udp_lan_ipv4()
}

fn fallback_udp_lan_ipv4() -> Option<String> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:80").ok()?;
    match sock.local_addr().ok()?.ip() {
        IpAddr::V4(v4) if !v4.is_loopback() && !is_tailscale_ipv4(v4) => Some(v4.to_string()),
        _ => None,
    }
}

fn is_tailscale_ipv4(ip: std::net::Ipv4Addr) -> bool {
    let octets = ip.octets();
    octets[0] == 100 && (octets[1] >= 64 && octets[1] <= 127)
}
