//! Authenticated loopback-only IPC server (`127.0.0.1:8444`) connecting
//! `agent-service` to the signed-in `agent-helper` tray window.

use crate::api::AppState;
use crate::camera_queue::{CaptureOutcome, PendingCapture};
use crate::photos::PhotoSource;
use crate::power::ScheduledPower;
use crate::relay::{probe_relay, RelayConfig, RelayManager};
use crate::store::{ActivityEntry, PairedDevice};
use crate::telemetry::TelemetrySample;
use anyhow::{Context, Result};
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::net::IpAddr;
use std::path::Path as FsPath;

pub const DEFAULT_IPC_PORT: u16 = 8444;

#[derive(Clone)]
pub struct IpcState {
    pub app: AppState,
    pub helper_token: String,
    pub https_port: u16,
    pub relay: Option<RelayManager>,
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

#[derive(Debug, Serialize)]
pub struct PendingCaptureResponse {
    pub job: Option<PendingCapture>,
    pub lock_screen: bool,
}

/// Generates a fresh per-run 256-bit helper token and writes it to `<data_dir>/helper.token`.
pub fn create_helper_token(data_dir: &FsPath) -> Result<String> {
    fs::create_dir_all(data_dir)
        .with_context(|| format!("failed to create data dir {}", data_dir.display()))?;
    let mut raw = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut raw);
    let token = hex::encode(raw);
    let token_path = data_dir.join("helper.token");
    fs::write(&token_path, &token)
        .with_context(|| format!("failed to write {}", token_path.display()))?;
    Ok(token)
}

pub fn format_qr_payload(
    laptop_name: &str,
    token: &str,
    cert_fingerprint: &str,
    relay_url: Option<&str>,
) -> String {
    match relay_url.map(str::trim).filter(|s| !s.is_empty()) {
        Some(r) => format!("lc://pair?host={laptop_name}&token={token}&fp={cert_fingerprint}&relay={r}"),
        None => format!("lc://pair?host={laptop_name}&token={token}&fp={cert_fingerprint}"),
    }
}

pub fn build_ipc_router(state: IpcState) -> Router {
    Router::new()
        .route("/internal/state", get(get_helper_state))
        .route("/internal/setup/terms", post(accept_terms))
        .route("/internal/setup/relay-and-pin", post(setup_relay_and_pin))
        .route("/internal/pin/verify", post(verify_pin))
        .route("/internal/pairing/refresh", post(refresh_pairing))
        .route("/internal/devices/:id/revoke", post(revoke_device))
        .route("/internal/settings", post(update_settings))
        .route("/internal/relay", post(update_relay))
        .route("/internal/camera/pending", get(get_pending_capture))
        .route("/internal/camera/upload", post(upload_captured_photo))
        .route("/internal/camera/failed", post(report_camera_failure))
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_helper_token,
        ))
        .with_state(state)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

async fn require_helper_token(
    State(state): State<IpcState>,
    req: Request,
    next: Next,
) -> Response {
    let headers: &HeaderMap = req.headers();
    let supplied = headers
        .get("x-helper-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    if !constant_time_eq(supplied.as_bytes(), state.helper_token.as_bytes()) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "code": "HELPER_AUTH_REQUIRED",
                "message": "invalid or missing X-Helper-Token header"
            })),
        )
            .into_response();
    }
    next.run(req).await
}

async fn accept_terms(State(state): State<IpcState>) -> Response {
    match state.app.store.set_setting_str("terms_accepted", "1") {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "accepted": true }))).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "code": "INTERNAL_ERROR", "message": err.to_string() })),
        )
            .into_response(),
    }
}

async fn setup_relay_and_pin(
    State(state): State<IpcState>,
    Json(req): Json<SetupRelayAndPinRequest>,
) -> Response {
    if state.app.store.has_active_device().unwrap_or(false) {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "code": "ALREADY_PAIRED",
                "message": "Setup is locked because a phone is already paired. Uninstall and reinstall Leash to change setup."
            })),
        )
            .into_response();
    }

    let url = req.relay_url.trim().trim_end_matches('/');
    let tok = req.relay_token.trim();
    if url.is_empty() || !url.starts_with("https://") {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "code": "INVALID_RELAY_URL",
                "message": "Enter a valid Cloudflare Worker URL starting with https://."
            })),
        )
            .into_response();
    }
    if tok.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "code": "INVALID_RELAY_TOKEN",
                "message": "Enter your Cloudflare relay token."
            })),
        )
            .into_response();
    }
    if req.pin.len() != 6 || !req.pin.bytes().all(|b| b.is_ascii_digit()) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "code": "INVALID_PIN",
                "message": "PIN must be exactly 6 digits."
            })),
        )
            .into_response();
    }

    // Verify relay reachability + token before saving anything.
    if let Err(reason) = probe_relay(url, tok).await {
        return (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "code": "RELAY_CHECK_FAILED",
                "message": reason
            })),
        )
            .into_response();
    }

    if let Err(err) = state.app.store.set_pin(&req.pin) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "code": "PIN_SAVE_FAILED", "message": err.to_string() })),
        )
            .into_response();
    }

    if let Some(relay) = &state.relay {
        if let Err(err) = relay.save_and_connect(RelayConfig {
            relay_url: url.to_string(),
            relay_token: tok.to_string(),
        }) {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "code": "RELAY_SAVE_FAILED", "message": err.to_string() })),
            )
                .into_response();
        }
    }

    let _ = state.app.store.create_pairing_token();
    let _ = state
        .app
        .store
        .log_activity("Cloud relay verified & PIN set", url, false);
    (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response()
}

async fn verify_pin(
    State(state): State<IpcState>,
    Json(req): Json<VerifyPinRequest>,
) -> Response {
    match state.app.store.verify_pin(&req.pin) {
        Ok(res) => {
            let status = if res.ok {
                StatusCode::OK
            } else if res.retry_after_secs > 0 && res.locked_until_unix > 0 {
                StatusCode::TOO_MANY_REQUESTS
            } else {
                StatusCode::UNAUTHORIZED
            };
            (status, Json(res)).into_response()
        }
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "code": "PIN_ERROR", "message": err.to_string() })),
        )
            .into_response(),
    }
}

async fn get_helper_state(State(state): State<IpcState>) -> Response {
    let has_device = state.app.store.has_active_device().unwrap_or(false);
    let (token, expires_at) = if has_device {
        (String::new(), 0)
    } else {
        match state.app.store.active_pairing_token() {
            Ok(Some(pair)) => pair,
            _ => match state.app.store.create_pairing_token() {
                Ok(pair) => pair,
                Err(_) => {
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(serde_json::json!({
                            "code": "INTERNAL_ERROR",
                            "message": "failed to load or generate pairing token"
                        })),
                    )
                        .into_response();
                }
            },
        }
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
    let (local_ip, tailscale_ip) = detect_addresses();
    let relay_url = state.relay.as_ref().and_then(|r| r.current_url());
    let relay_snap = state
        .relay
        .as_ref()
        .map(|r| r.status())
        .unwrap_or_else(|| crate::relay::RelayStatusSnapshot {
            state: "idle".to_string(),
            error: None,
        });
    let (pin_failed_attempts, pin_locked_until) = state.app.store.pin_lockout_state();
    let qr_payload = if has_device {
        String::new()
    } else {
        format_qr_payload(
            &state.app.laptop_name,
            &token,
            &state.app.cert_fingerprint,
            relay_url.as_deref(),
        )
    };

    let resp = HelperStateResponse {
        laptop_name: state.app.laptop_name.clone(),
        cert_fingerprint: state.app.cert_fingerprint.clone(),
        https_port: state.https_port,
        local_address: format!("{local_ip}:{}", state.https_port),
        tailscale_address: tailscale_ip.map(|ip| format!("{ip}:{}", state.https_port)),
        relay_url,
        relay_status: relay_snap.state,
        relay_error: relay_snap.error,
        connection_type: state.app.connection_type(),
        terms_accepted: state.app.store.terms_accepted(),
        pin_set: state.app.store.has_pin(),
        setup_complete: state.app.store.setup_complete(),
        pin_failed_attempts,
        pin_locked_until,
        paused: state.app.is_paused(),
        camera_enabled: state.app.is_camera_enabled(),
        qr_payload,
        qr_expires_at: expires_at,
        paired_devices,
        scheduled_power: state.app.power.current_scheduled(),
        recent_activity,
        telemetry: state.app.telemetry.latest(),
    };
    (StatusCode::OK, Json(resp)).into_response()
}

async fn refresh_pairing(State(state): State<IpcState>) -> Response {
    if state.app.store.has_active_device().unwrap_or(false) {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "code": "ALREADY_PAIRED",
                "message": "This laptop is already paired with one phone. Uninstall and reinstall Leash to pair a different phone."
            })),
        )
            .into_response();
    }
    match state.app.store.create_pairing_token() {
        Ok((token, expires_at)) => {
            let relay_url = state.relay.as_ref().and_then(|r| r.current_url());
            let _ = state.app.store.log_activity(
                "Pairing QR rotated",
                "One-time code valid for 60 seconds",
                false,
            );
            (
                StatusCode::OK,
                Json(RefreshPairingResponse {
                    qr_payload: format_qr_payload(
                        &state.app.laptop_name,
                        &token,
                        &state.app.cert_fingerprint,
                        relay_url.as_deref(),
                    ),
                    qr_expires_at: expires_at,
                }),
            )
                .into_response()
        }
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "code": "INTERNAL_ERROR",
                "message": "failed to create pairing token"
            })),
        )
            .into_response(),
    }
}

async fn revoke_device(
    State(_state): State<IpcState>,
    Path(_device_id): Path<String>,
) -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({
            "code": "ONE_PHONE_ONLY",
            "message": "Leash allows one paired phone. To change phones, uninstall and reinstall Leash on Windows."
        })),
    )
        .into_response()
}

async fn update_settings(
    State(state): State<IpcState>,
    Json(req): Json<UpdateSettingsRequest>,
) -> Response {
    if let Some(paused) = req.paused {
        state.app.set_paused(paused);
        let _ = state.app.store.save_setting("paused", paused);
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

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "paused": state.app.is_paused(),
            "camera_enabled": state.app.is_camera_enabled()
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

async fn upload_captured_photo(
    State(state): State<IpcState>,
    Json(req): Json<UploadPhotoRequest>,
) -> Response {
    let bytes = match base64::engine::general_purpose::STANDARD.decode(req.image_base64.trim()) {
        Ok(b) if !b.is_empty() && b.len() <= 5 * 1024 * 1024 => b,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "code": "INVALID_IMAGE",
                    "message": "image_base64 must decode to 1 B..=5 MB"
                })),
            )
                .into_response();
        }
    };

    match state
        .app
        .photos
        .save_photo(req.source, &bytes, &req.note, req.notice_shown)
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
                "Notice pending"
            };
            let _ = state.app.store.log_activity(
                title,
                &format!("{} · {notice_label} (encrypted)", req.note),
                req.source == PhotoSource::WrongPassword,
            );
            if let Some(id) = req.request_id.as_deref() {
                state
                    .app
                    .camera_queue
                    .complete(id, CaptureOutcome::Uploaded { photo_id: meta.id.clone() });
            }
            (StatusCode::OK, Json(serde_json::json!({ "photo": meta }))).into_response()
        }
        Ok(None) => {
            // Skipped due to Event ID 4625 30-second cooldown.
            if let Some(id) = req.request_id.as_deref() {
                state.app.camera_queue.complete(
                    id,
                    CaptureOutcome::Failed {
                        reason: "skipped due to wrong-password cooldown".to_string(),
                    },
                );
            }
            (
                StatusCode::OK,
                Json(serde_json::json!({ "skipped": true, "reason": "cooldown" })),
            )
                .into_response()
        }
        Err(err) => {
            if let Some(id) = req.request_id.as_deref() {
                state.app.camera_queue.complete(
                    id,
                    CaptureOutcome::Failed {
                        reason: err.to_string(),
                    },
                );
            }
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "code": "INTERNAL_ERROR",
                    "message": format!("failed to encrypt photo: {err}")
                })),
            )
                .into_response()
        }
    }
}

async fn report_camera_failure(
    State(state): State<IpcState>,
    Json(req): Json<CameraFailedRequest>,
) -> Response {
    let _ = state
        .app
        .store
        .log_activity("Camera capture failed", &req.reason, true);
    state.app.camera_queue.complete(
        &req.request_id,
        CaptureOutcome::Failed {
            reason: req.reason,
        },
    );
    (StatusCode::OK, Json(serde_json::json!({ "recorded": true }))).into_response()
}

async fn update_relay(
    State(state): State<IpcState>,
    Json(cfg): Json<RelayConfig>,
) -> Response {
    if state.app.store.has_active_device().unwrap_or(false) {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "code": "ALREADY_PAIRED",
                "message": "Relay settings are locked after pairing. Uninstall and reinstall Leash to change relay settings."
            })),
        )
            .into_response();
    }
    let Some(relay) = &state.relay else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({"code":"RELAY_UNAVAILABLE","message":"relay manager not initialized"})),
        )
            .into_response();
    };
    match relay.save_and_connect(cfg) {
        Ok(()) => {
            let url = relay.current_url();
            let _ = state.app.store.log_activity(
                "Cloudflare relay updated",
                url.as_deref().unwrap_or("Disabled"),
                false,
            );
            (StatusCode::OK, Json(serde_json::json!({ "relay_url": url }))).into_response()
        }
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"code":"RELAY_SAVE_FAILED","message":err.to_string()})),
        )
            .into_response(),
    }
}

/// Best-effort discovery of the laptop's real LAN IPv4 (skipping virtual/VPN adapters
/// like CloudflareWARP `172.16.0.2`, Tailscale, WSL, Hyper-V, VMware, VirtualBox).
fn detect_addresses() -> (String, Option<String>) {
    static CACHED: std::sync::OnceLock<std::sync::Mutex<(std::time::Instant, String)>> =
        std::sync::OnceLock::new();
    let cache = CACHED.get_or_init(|| {
        std::sync::Mutex::new((
            std::time::Instant::now() - std::time::Duration::from_secs(60),
            String::new(),
        ))
    });
    if let Ok(guard) = cache.lock() {
        if guard.0.elapsed() < std::time::Duration::from_secs(15) && !guard.1.is_empty() {
            return (guard.1.clone(), None);
        }
    }

    let picked = detect_physical_lan_ipv4().unwrap_or_else(|| "127.0.0.1".to_string());
    if let Ok(mut guard) = cache.lock() {
        guard.0 = std::time::Instant::now();
        guard.1 = picked.clone();
    }
    (picked, None)
}

#[cfg(target_os = "windows")]
fn detect_physical_lan_ipv4() -> Option<String> {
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
    if let Ok(out) = std::process::Command::new("powershell.exe")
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
