//! HTTPS API router following the LaptopControl/Leash communication contract.
//!
//! Hardening (`SEC-02`, `SEC-08`, `SEC-17`, `SEC-22`, `SEC-24`, `SEC-25`, `SEC-41`, `SEC-43`, `SEC-47`):
//! - Application-layer E2EE v1 middleware (`X-Leash-E2EE: v1` + `X-Leash-E2EE-Eph`).
//!   - Rejects `POST /pair` over relay (`ViaRelay(true)`) unless E2EE v1 is active (`403 E2EE_REQUIRED`).
//!   - Verifies `X-Signature` over raw wire body bytes BEFORE decrypting protected requests.
//! - Uses Axum extensions (`ViaRelay`, `RelayAuthOnly`) instead of trusting caller headers.
//! - Checks required auth headers BEFORE buffering request bodies; route-scoped body limits.
//! - Enforces concurrency limits, timeouts, per-IP rate limiting, and max `/live` WS sockets.
//! - Enforces `is_paused()` on `/pair`, `/activity`, `/live` (existing + new), `/power`, `/camera`, `/photos*`.
//! - Attaches `X-Content-Type-Options: nosniff` and `Cache-Control: no-store` on all responses.
//! - Returns real `notice_shown` outcome from helper capture upload (never hardcoded `true`).

use crate::auth::{self, AuthError};
use crate::camera_queue::{CameraQueue, CaptureOutcome};
use crate::e2ee::{self, E2eeIdentity, HEADER_E2EE, HEADER_E2EE_EPH};
use crate::mdns::MdnsController;
use crate::photos::{self, PhotoSource, PhotoStore};
use crate::power::{PowerAction, PowerManager, ScheduledPower};
use crate::store::Store;
use crate::telemetry::{SensorAvailability, TelemetryHub, TelemetrySample};
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use p256::ecdsa::VerifyingKey;
use p256::pkcs8::DecodePublicKey;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{Notify, Semaphore};

pub const JSON_BODY_LIMIT: usize = 16 * 1024;
pub const MAX_E2EE_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_LIVE_WS_CLIENTS: usize = 4;
const MAX_CONCURRENT_REQUESTS: usize = 32;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const RATE_WINDOW: Duration = Duration::from_secs(60);
const PAIR_RATE_LIMIT: usize = 10;
const API_RATE_LIMIT: usize = 120;

/// Axum request extension set strictly inside `relay.rs::dispatch_local`.
/// Never derived from caller-supplied `x-via-relay` headers (`SEC-17`).
#[derive(Debug, Clone, Copy)]
pub struct ViaRelay(pub bool);

/// Axum request extension set strictly inside `relay.rs::dispatch_local`
/// for the Durable Object's `/live` auth pre-check (`SEC-17`).
#[derive(Debug, Clone, Copy)]
pub struct RelayAuthOnly(pub bool);

#[derive(Clone)]
pub struct ServiceFlags {
    pub paused: Arc<AtomicBool>,
    pub camera_enabled: Arc<AtomicBool>,
    pub mdns_enabled: Arc<AtomicBool>,
}

impl ServiceFlags {
    #[cfg(test)]
    pub fn new(paused: bool, camera_enabled: bool) -> Self {
        Self::with_mdns(paused, camera_enabled, true)
    }

    pub fn with_mdns(paused: bool, camera_enabled: bool, mdns_enabled: bool) -> Self {
        Self {
            paused: Arc::new(AtomicBool::new(paused)),
            camera_enabled: Arc::new(AtomicBool::new(camera_enabled)),
            mdns_enabled: Arc::new(AtomicBool::new(mdns_enabled)),
        }
    }
}

#[derive(Default)]
struct RateBuckets {
    map: HashMap<String, VecDeque<Instant>>,
}

impl RateBuckets {
    fn check(&mut self, key: String, max_hits: usize, now: Instant) -> bool {
        if self.map.len() > 1024 {
            self.map.retain(|_, q| {
                while let Some(front) = q.front() {
                    if now.duration_since(*front) > RATE_WINDOW {
                        q.pop_front();
                    } else {
                        break;
                    }
                }
                !q.is_empty()
            });
        }
        let q = self.map.entry(key).or_default();
        while let Some(front) = q.front() {
            if now.duration_since(*front) > RATE_WINDOW {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= max_hits {
            return false;
        }
        q.push_back(now);
        true
    }
}

#[derive(Clone)]
pub struct ApiGuards {
    concurrency: Arc<Semaphore>,
    rate: Arc<Mutex<RateBuckets>>,
}

impl Default for ApiGuards {
    fn default() -> Self {
        Self {
            concurrency: Arc::new(Semaphore::new(MAX_CONCURRENT_REQUESTS)),
            rate: Arc::new(Mutex::new(RateBuckets::default())),
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub laptop_name: String,
    pub cert_fingerprint: String,
    pub store: Store,
    pub power: PowerManager,
    pub telemetry: TelemetryHub,
    pub photos: PhotoStore,
    pub camera_queue: CameraQueue,
    pub flags: ServiceFlags,
    pub last_connection_type: Arc<Mutex<String>>,
    pub e2ee: E2eeIdentity,
    pub disconnect_live: Arc<Notify>,
    pub active_live_ws: Arc<AtomicUsize>,
    pub mdns: Option<MdnsController>,
    pub photo_retention_days: i64,
    pub wrong_password_alerts: Arc<AtomicBool>,
    pub guards: ApiGuards,
}

impl AppState {
    pub fn record_connection_type(&self, via_relay: bool) {
        let kind = if via_relay { "cloud" } else { "local" };
        let mut g = self
            .last_connection_type
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *g = kind.to_string();
    }

    pub fn connection_type(&self) -> String {
        self.last_connection_type
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn is_paused(&self) -> bool {
        self.flags.paused.load(Ordering::Relaxed)
    }

    pub fn set_paused(&self, paused: bool) {
        self.flags.paused.store(paused, Ordering::Relaxed);
        self.sync_mdns();
    }

    pub fn is_camera_enabled(&self) -> bool {
        self.flags.camera_enabled.load(Ordering::Relaxed)
    }

    pub fn set_camera_enabled(&self, enabled: bool) {
        self.flags.camera_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn is_mdns_enabled(&self) -> bool {
        self.flags.mdns_enabled.load(Ordering::Relaxed)
    }

    pub fn set_mdns_enabled(&self, enabled: bool) {
        self.flags.mdns_enabled.store(enabled, Ordering::Relaxed);
        self.sync_mdns();
    }

    pub fn sync_mdns(&self) {
        if let Some(mdns) = &self.mdns {
            mdns.set_active(self.is_mdns_enabled() && !self.is_paused());
        }
    }

    pub fn disconnect_all_live_clients(&self) {
        self.disconnect_live.notify_waiters();
    }
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub code: &'static str,
    pub message: String,
}

fn json_error(status: StatusCode, code: &'static str, message: impl Into<String>) -> Response {
    (
        status,
        Json(ErrorResponse {
            code,
            message: message.into(),
        }),
    )
        .into_response()
}

pub fn attach_security_headers(headers: &mut HeaderMap) {
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
}

#[derive(Debug, Deserialize)]
pub struct PairRequest {
    pub token: String,
    pub device_id: String,
    pub device_name: String,
    #[serde(default)]
    pub device_model: String,
    pub public_key_spki_b64: String,
}

#[derive(Debug, Serialize)]
pub struct PairResponse {
    pub laptop_name: String,
    pub cert_fingerprint: String,
    pub paired: bool,
    pub telemetry_key: String,
}

#[derive(Debug, Deserialize)]
pub struct PowerRequest {
    pub action: PowerAction,
    #[serde(default)]
    pub delay_seconds: u64,
}

#[derive(Debug, Serialize)]
pub struct StatusResponse {
    pub laptop_name: String,
    pub state: &'static str,
    pub uptime_seconds: u64,
    pub scheduled_power: Option<ScheduledPower>,
    pub sensors: SensorAvailability,
    pub telemetry: TelemetrySample,
    pub photo_retention_days: i64,
    pub wrong_password_alerts: bool,
}

pub fn build_router(state: AppState) -> Router {
    let protected = Router::new()
        .route("/status", get(get_status))
        .route("/activity", get(get_activity))
        .route("/live", get(ws_live))
        .route("/power", post(post_power).delete(delete_power))
        .route("/camera", post(post_camera))
        .route("/photos", get(get_photos))
        .route("/photos/:id", get(get_photo_by_id).delete(delete_photo_by_id))
        .layer(DefaultBodyLimit::max(JSON_BODY_LIMIT))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_signed_and_e2ee,
        ));

    let pair_route = Router::new()
        .route("/pair", post(post_pair))
        .layer(DefaultBodyLimit::max(JSON_BODY_LIMIT))
        .route_layer(middleware::from_fn_with_state(state.clone(), e2ee_pair_layer));

    Router::new()
        .route("/health", get(get_health))
        .merge(pair_route)
        .merge(protected)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            api_guard_and_headers,
        ))
        .with_state(state)
}

async fn api_guard_and_headers(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let _permit = match state.guards.concurrency.clone().try_acquire_owned() {
        Ok(p) => p,
        Err(_) => {
            let mut r = json_error(StatusCode::SERVICE_UNAVAILABLE, "SERVER_BUSY", "too many concurrent requests");
            attach_security_headers(r.headers_mut());
            return r;
        }
    };

    let via_relay = req
        .extensions()
        .get::<ViaRelay>()
        .is_some_and(|v| v.0);
    let ip_key = if via_relay {
        "relay".to_string()
    } else {
        req.extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip().to_string())
            .unwrap_or_else(|| "direct".to_string())
    };
    let is_pair = req.uri().path() == "/pair";
    let (bucket, limit) = if is_pair {
        (format!("pair:{ip_key}"), PAIR_RATE_LIMIT)
    } else {
        (format!("api:{ip_key}"), API_RATE_LIMIT)
    };
    let allowed = state
        .guards
        .rate
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .check(bucket, limit, Instant::now());
    if !allowed {
        let mut r = json_error(StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED", "rate limit exceeded");
        attach_security_headers(r.headers_mut());
        return r;
    }

    let mut resp = match tokio::time::timeout(REQUEST_TIMEOUT, next.run(req)).await {
        Ok(r) => r,
        Err(_) => json_error(StatusCode::REQUEST_TIMEOUT, "TIMEOUT", "request timed out"),
    };
    attach_security_headers(resp.headers_mut());
    resp
}

async fn get_health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

fn parse_e2ee_header(headers: &HeaderMap) -> Result<Option<String>, Response> {
    let Some(ver_val) = headers.get(HEADER_E2EE) else {
        return Ok(None);
    };
    let ver = ver_val.to_str().unwrap_or("").trim();
    if ver != e2ee::E2EE_VERSION {
        return Err(json_error(
            StatusCode::BAD_REQUEST,
            "E2EE_INVALID_VERSION",
            "unsupported X-Leash-E2EE version",
        ));
    }
    let eph = headers
        .get(HEADER_E2EE_EPH)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            json_error(
                StatusCode::BAD_REQUEST,
                "E2EE_MISSING_EPH",
                "X-Leash-E2EE-Eph header is required",
            )
        })?;
    Ok(Some(eph.to_string()))
}

async fn encrypt_response_if_needed(
    e2ee: &E2eeIdentity,
    keys: &e2ee::SessionKeys,
    method: &str,
    path: &str,
    resp: Response,
) -> Response {
    let status = resp.status();
    if status == StatusCode::SWITCHING_PROTOCOLS {
        return resp;
    }
    let (mut parts, body) = resp.into_parts();
    let plain = match axum::body::to_bytes(body, MAX_E2EE_RESPONSE_BYTES).await {
        Ok(b) => b,
        Err(_) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "E2EE_RESPONSE_TOO_LARGE",
                "response exceeded E2EE limit",
            );
        }
    };
    let encrypted = match e2ee.encrypt_response(keys, method, path, status.as_u16(), &plain) {
        Ok(b) => b,
        Err(_) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "E2EE_ENCRYPT_FAILED",
                "failed to encrypt response",
            );
        }
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    parts
        .headers
        .insert(HEADER_E2EE, HeaderValue::from_static(e2ee::E2EE_VERSION));
    attach_security_headers(&mut parts.headers);
    Response::from_parts(parts, axum::body::Body::from(encrypted))
}

async fn e2ee_pair_layer(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    if state.is_paused() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "remote access is paused on the laptop",
        );
    }
    if !req.uri().query().unwrap_or("").is_empty() {
        return json_error(
            StatusCode::BAD_REQUEST,
            "INVALID_QUERY",
            "unexpected query string",
        );
    }

    let via_relay = req
        .extensions()
        .get::<ViaRelay>()
        .is_some_and(|v| v.0);
    let eph = match parse_e2ee_header(req.headers()) {
        Ok(e) => e,
        Err(resp) => return resp,
    };

    // Never allow plaintext pairing tokens over a relay (`SEC-02`).
    if via_relay && eph.is_none() {
        return json_error(
            StatusCode::FORBIDDEN,
            "E2EE_REQUIRED",
            "pairing over relay requires X-Leash-E2EE: v1",
        );
    }

    let Some(eph_b64) = eph else {
        return next.run(req).await;
    };

    let keys = match state.e2ee.derive_session_keys(&eph_b64) {
        Ok(k) => k,
        Err(_) => {
            return json_error(
                StatusCode::BAD_REQUEST,
                "E2EE_INVALID_EPH",
                "invalid X-Leash-E2EE-Eph key",
            );
        }
    };

    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let (mut parts, body) = req.into_parts();
    let wire_bytes = match axum::body::to_bytes(body, JSON_BODY_LIMIT).await {
        Ok(b) => b,
        Err(_) => {
            return json_error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "BODY_TOO_LARGE",
                "request body exceeded limit",
            );
        }
    };
    let plain_bytes = match state.e2ee.decrypt_request(&keys, &method, &path, &wire_bytes) {
        Ok(b) => b,
        Err(_) => {
            return json_error(
                StatusCode::BAD_REQUEST,
                "E2EE_DECRYPT_FAILED",
                "failed to decrypt E2EE pairing request",
            );
        }
    };

    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    let rebuilt = Request::from_parts(parts, axum::body::Body::from(plain_bytes));
    let resp = next.run(rebuilt).await;
    encrypt_response_if_needed(&state.e2ee, &keys, &method, &path, resp).await
}

fn is_valid_pair_field(s: &str, max_len: usize, allow_empty: bool) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return allow_empty;
    }
    trimmed.len() <= max_len && !trimmed.chars().any(|c| c.is_control())
}

async fn post_pair(
    State(state): State<AppState>,
    req: Request,
) -> Response {
    if state.is_paused() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "remote access is paused on the laptop",
        );
    }
    let via_relay = req
        .extensions()
        .get::<ViaRelay>()
        .is_some_and(|v| v.0);
    let body_bytes = match axum::body::to_bytes(req.into_body(), JSON_BODY_LIMIT).await {
        Ok(b) => b,
        Err(_) => {
            return json_error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "BODY_TOO_LARGE",
                "pairing request body too large",
            );
        }
    };
    let req: PairRequest = match serde_json::from_slice(&body_bytes) {
        Ok(r) => r,
        Err(_) => {
            return json_error(
                StatusCode::BAD_REQUEST,
                "PAIR_INVALID_REQUEST",
                "invalid pairing JSON payload",
            );
        }
    };

    if !is_valid_pair_field(&req.token, 128, false)
        || !is_valid_pair_field(&req.device_id, 128, false)
        || !is_valid_pair_field(&req.device_name, 128, true)
        || !is_valid_pair_field(&req.device_model, 128, true)
        || !is_valid_pair_field(&req.public_key_spki_b64, 256, false)
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "PAIR_INVALID_REQUEST",
            "pairing fields missing, too long, or contain invalid characters",
        );
    }

    // Validate the supplied public key is a valid P-256 SubjectPublicKeyInfo before consuming the token.
    let key_der = match base64::engine::general_purpose::STANDARD.decode(req.public_key_spki_b64.trim()) {
        Ok(b) => b,
        Err(_) => {
            return json_error(
                StatusCode::BAD_REQUEST,
                "PAIR_INVALID_KEY",
                "public_key_spki_b64 must be valid base64",
            );
        }
    };
    if VerifyingKey::from_public_key_der(&key_der).is_err() {
        return json_error(
            StatusCode::BAD_REQUEST,
            "PAIR_INVALID_KEY",
            "public key must be a valid ECDSA P-256 SPKI DER key",
        );
    }

    let device_name = req.device_name.trim();
    let model = if req.device_model.trim().is_empty() {
        device_name
    } else {
        req.device_model.trim()
    };

    match state.store.pair_single_device(
        req.token.trim(),
        req.device_id.trim(),
        device_name,
        model,
        req.public_key_spki_b64.trim(),
    ) {
        Ok(Ok(())) => {
            state.record_connection_type(via_relay);
            let _ = state.store.log_activity(
                "Device paired",
                &format!("Paired {device_name} ({model})"),
                false,
            );
            (
                StatusCode::OK,
                Json(PairResponse {
                    laptop_name: state.laptop_name,
                    cert_fingerprint: state.cert_fingerprint,
                    paired: true,
                    telemetry_key: state.e2ee.telemetry_key_b64url().to_string(),
                }),
            )
                .into_response()
        }
        Ok(Err("ALREADY_PAIRED")) => json_error(
            StatusCode::CONFLICT,
            "ALREADY_PAIRED",
            "This laptop is already paired with another phone. Unpair from the Windows app (with PIN) to change phones.",
        ),
        Ok(Err(_)) => json_error(
            StatusCode::UNAUTHORIZED,
            "PAIR_TOKEN_INVALID",
            "pairing token is expired, invalid, or already used",
        ),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            "failed to complete pairing",
        ),
    }
}

async fn require_signed_and_e2ee(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    // Reject unexpected query strings on protected routes so path === full canonical target (`SEC-41`).
    if !req.uri().query().unwrap_or("").is_empty() {
        return json_error(
            StatusCode::BAD_REQUEST,
            "INVALID_QUERY",
            "unexpected query string",
        );
    }

    // Check required auth header presence BEFORE buffering request body (`SEC-22`).
    if let Err(err) = auth::check_required_headers(req.headers()) {
        return json_error(StatusCode::UNAUTHORIZED, err.code(), err.to_string());
    }

    let eph = match parse_e2ee_header(req.headers()) {
        Ok(e) => e,
        Err(resp) => return resp,
    };

    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let via_relay = req
        .extensions()
        .get::<ViaRelay>()
        .is_some_and(|v| v.0);
    let headers: HeaderMap = req.headers().clone();

    let (mut parts, body) = req.into_parts();
    let wire_bytes: Bytes = match axum::body::to_bytes(body, JSON_BODY_LIMIT).await {
        Ok(b) => b,
        Err(_) => {
            return json_error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "BODY_TOO_LARGE",
                "request body exceeded limit",
            );
        }
    };

    // Always verify ECDSA signature over the RAW WIRE BODY BYTES first (`SEC-02`).
    match auth::verify_request(&state.store, &method, &path, &headers, &wire_bytes) {
        Ok(_device_id) => {
            state.record_connection_type(via_relay);
        }
        Err(err) => {
            let status = match err {
                AuthError::Internal => StatusCode::INTERNAL_SERVER_ERROR,
                _ => StatusCode::UNAUTHORIZED,
            };
            return json_error(status, err.code(), err.to_string());
        }
    }

    if let Some(eph_b64) = eph {
        let keys = match state.e2ee.derive_session_keys(&eph_b64) {
            Ok(k) => k,
            Err(_) => {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    "E2EE_INVALID_EPH",
                    "invalid X-Leash-E2EE-Eph key",
                );
            }
        };
        let plain_bytes = match state.e2ee.decrypt_request(&keys, &method, &path, &wire_bytes) {
            Ok(b) => b,
            Err(_) => {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    "E2EE_DECRYPT_FAILED",
                    "failed to decrypt E2EE request body",
                );
            }
        };
        parts.headers.remove(header::CONTENT_LENGTH);
        let rebuilt = Request::from_parts(parts, axum::body::Body::from(plain_bytes));
        let resp = next.run(rebuilt).await;
        encrypt_response_if_needed(&state.e2ee, &keys, &method, &path, resp).await
    } else {
        let rebuilt = Request::from_parts(parts, axum::body::Body::from(wire_bytes));
        next.run(rebuilt).await
    }
}

async fn get_status(State(state): State<AppState>) -> Json<StatusResponse> {
    let sample = state.telemetry.latest();
    Json(StatusResponse {
        laptop_name: state.laptop_name.clone(),
        state: if state.is_paused() { "paused" } else { "online" },
        uptime_seconds: sample.uptime_seconds,
        scheduled_power: state.power.current_scheduled(),
        sensors: sample.sensors(),
        telemetry: sample,
        photo_retention_days: state.photo_retention_days,
        wrong_password_alerts: state.wrong_password_alerts.load(Ordering::Relaxed),
    })
}

async fn get_activity(State(state): State<AppState>) -> Response {
    if state.is_paused() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "remote access is paused on the laptop",
        );
    }
    match state.store.list_recent_activity(25) {
        Ok(items) => (StatusCode::OK, Json(serde_json::json!({ "activity": items }))).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            "failed to read activity log",
        ),
    }
}

struct LiveWsGuard(Arc<AtomicUsize>);

impl Drop for LiveWsGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

async fn ws_live(
    State(state): State<AppState>,
    req: Request,
) -> Response {
    if state.is_paused() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "remote access is paused on the laptop",
        );
    }
    // Only trust Axum extension attached by relay.rs, NEVER raw x-relay-auth-only header (`SEC-17`).
    if req
        .extensions()
        .get::<RelayAuthOnly>()
        .is_some_and(|v| v.0)
    {
        return (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    }

    let ws = axum::extract::FromRequestParts::from_request_parts(&mut req.into_parts().0, &state).await;
    let ws: WebSocketUpgrade = match ws {
        Ok(u) => u,
        Err(_) => {
            return json_error(
                StatusCode::UPGRADE_REQUIRED,
                "UPGRADE_REQUIRED",
                "WebSocket upgrade required",
            );
        }
    };

    let prev = state.active_live_ws.fetch_add(1, Ordering::SeqCst);
    if prev >= MAX_LIVE_WS_CLIENTS {
        state.active_live_ws.fetch_sub(1, Ordering::SeqCst);
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "TOO_MANY_WS_CLIENTS",
            "maximum live WebSocket connections reached",
        );
    }
    let guard = LiveWsGuard(state.active_live_ws.clone());
    let telemetry = state.telemetry.clone();
    let disconnect = state.disconnect_live.clone();
    ws.max_message_size(16 * 1024)
        .max_frame_size(16 * 1024)
        .on_upgrade(move |socket| handle_live_socket(socket, telemetry, disconnect, guard))
}

async fn handle_live_socket(
    mut socket: WebSocket,
    telemetry: TelemetryHub,
    disconnect: Arc<Notify>,
    _guard: LiveWsGuard,
) {
    // Send the most recent sample immediately on connect.
    if let Ok(json) = serde_json::to_string(&telemetry.latest()) {
        if socket.send(Message::Text(json)).await.is_err() {
            return;
        }
    }

    let mut rx = telemetry.subscribe();
    loop {
        tokio::select! {
            _ = disconnect.notified() => {
                let _ = socket.send(Message::Close(None)).await;
                break;
            }
            sample = rx.recv() => {
                match sample {
                    Ok(s) => {
                        if let Ok(json) = serde_json::to_string(&s) {
                            if socket.send(Message::Text(json)).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}

async fn post_power(
    State(state): State<AppState>,
    Json(req): Json<PowerRequest>,
) -> Response {
    if state.is_paused() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "remote access is paused on the laptop",
        );
    }
    match state.power.trigger(req.action, req.delay_seconds) {
        Ok(scheduled) => {
            let detail = match &scheduled {
                Some(s) => format!("Scheduled {} for unix {}", s.action.as_str(), s.execute_at_unix),
                None => format!("Executed {} immediately", req.action.as_str()),
            };
            let _ = state.store.log_activity(
                &format!("Power command: {}", req.action.as_str()),
                &detail,
                matches!(req.action, PowerAction::Restart | PowerAction::Shutdown),
            );
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "action": req.action,
                    "scheduled": scheduled,
                })),
            )
                .into_response()
        }
        Err(msg) => json_error(StatusCode::BAD_REQUEST, "POWER_INVALID_REQUEST", msg),
    }
}

async fn delete_power(State(state): State<AppState>) -> Response {
    if state.is_paused() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "remote access is paused on the laptop",
        );
    }
    match state.power.cancel() {
        Some(action) => {
            let _ = state.store.log_activity(
                "Timed power cancelled",
                &format!("Cancelled pending {}", action.as_str()),
                false,
            );
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "cancelled": action,
                })),
            )
                .into_response()
        }
        None => json_error(
            StatusCode::NOT_FOUND,
            "POWER_NONE_SCHEDULED",
            "no timed power action is currently scheduled",
        ),
    }
}

async fn post_camera(State(state): State<AppState>) -> Response {
    if state.is_paused() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "remote access is paused on the laptop",
        );
    }
    if !state.is_camera_enabled() {
        return json_error(
            StatusCode::FORBIDDEN,
            "CAMERA_DISABLED",
            "camera capture is disabled in the laptop tray window",
        );
    }

    let (job, rx) = state
        .camera_queue
        .enqueue(PhotoSource::Manual, "On-demand capture");

    match tokio::time::timeout(Duration::from_secs(12), rx).await {
        Ok(Ok(CaptureOutcome::Uploaded {
            photo_id,
            notice_shown,
        })) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "photo_id": photo_id,
                "notice_shown": notice_shown
            })),
        )
            .into_response(),
        Ok(Ok(CaptureOutcome::Failed { reason })) => {
            json_error(StatusCode::BAD_GATEWAY, "CAMERA_CAPTURE_FAILED", reason)
        }
        Ok(Err(_)) | Err(_) => {
            state.camera_queue.cancel(&job.request_id);
            json_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "CAMERA_HELPER_UNAVAILABLE",
                "camera capture timed out — make sure the Leash tray helper is running and signed in",
            )
        }
    }
}

async fn get_photos(State(state): State<AppState>) -> Response {
    if state.is_paused() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "remote access is paused on the laptop",
        );
    }
    match state.photos.list_photos() {
        Ok(photos) => (StatusCode::OK, Json(serde_json::json!({ "photos": photos }))).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            "failed to list encrypted photos",
        ),
    }
}

async fn get_photo_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    if state.is_paused() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "remote access is paused on the laptop",
        );
    }
    if !photos::is_valid_photo_id(&id) {
        return json_error(StatusCode::BAD_REQUEST, "INVALID_PHOTO_ID", "invalid photo ID");
    }
    match state.photos.read_photo_bytes(&id) {
        Ok(Some(bytes)) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "image/jpeg")],
            bytes,
        )
            .into_response(),
        Ok(None) => json_error(
            StatusCode::NOT_FOUND,
            "PHOTO_NOT_FOUND",
            "photo not found",
        ),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            "failed to decrypt photo",
        ),
    }
}

async fn delete_photo_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    if state.is_paused() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "remote access is paused on the laptop",
        );
    }
    if !photos::is_valid_photo_id(&id) {
        return json_error(StatusCode::BAD_REQUEST, "INVALID_PHOTO_ID", "invalid photo ID");
    }
    match state.photos.delete_photo(&id) {
        Ok(true) => {
            let _ = state.store.log_activity("Photo deleted", &format!("Removed {id}"), false);
            (StatusCode::OK, Json(serde_json::json!({ "deleted": id }))).into_response()
        }
        Ok(false) => json_error(
            StatusCode::NOT_FOUND,
            "PHOTO_NOT_FOUND",
            "photo not found",
        ),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            "failed to delete photo",
        ),
    }
}
