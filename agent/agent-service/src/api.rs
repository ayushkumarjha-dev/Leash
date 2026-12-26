//! HTTPS API router following the LaptopControl communication contract.

use crate::auth::{self, AuthError};
use crate::camera_queue::{CameraQueue, CaptureOutcome};
use crate::photos::{PhotoSource, PhotoStore};
use crate::power::{PowerAction, PowerManager, ScheduledPower};
use crate::store::Store;
use crate::telemetry::{SensorAvailability, TelemetryHub, TelemetrySample};
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use p256::ecdsa::VerifyingKey;
use p256::pkcs8::DecodePublicKey;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct ServiceFlags {
    pub paused: Arc<AtomicBool>,
    pub camera_enabled: Arc<AtomicBool>,
}

impl ServiceFlags {
    pub fn new(paused: bool, camera_enabled: bool) -> Self {
        Self {
            paused: Arc::new(AtomicBool::new(paused)),
            camera_enabled: Arc::new(AtomicBool::new(camera_enabled)),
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
}

impl AppState {
    pub fn record_connection_type(&self, headers: &HeaderMap) {
        let kind = if headers.contains_key("x-via-relay") {
            "cloud"
        } else {
            "local"
        };
        if let Ok(mut g) = self.last_connection_type.lock() {
            *g = kind.to_string();
        }
    }

    pub fn connection_type(&self) -> String {
        self.last_connection_type
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "unknown".to_string())
    }
    pub fn is_paused(&self) -> bool {
        self.flags.paused.load(Ordering::Relaxed)
    }

    pub fn set_paused(&self, paused: bool) {
        self.flags.paused.store(paused, Ordering::Relaxed);
    }

    pub fn is_camera_enabled(&self) -> bool {
        self.flags.camera_enabled.load(Ordering::Relaxed)
    }

    pub fn set_camera_enabled(&self, enabled: bool) {
        self.flags.camera_enabled.store(enabled, Ordering::Relaxed);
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
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_signed_request,
        ));

    Router::new()
        .route("/health", get(get_health))
        .route("/pair", post(post_pair))
        .merge(protected)
        .with_state(state)
}

async fn get_health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn post_pair(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PairRequest>,
) -> Response {
    if state.is_paused() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_PAUSED",
            "remote access is paused on the laptop",
        );
    }
    if req.token.trim().is_empty()
        || req.device_id.trim().is_empty()
        || req.public_key_spki_b64.trim().is_empty()
    {
        return json_error(
            StatusCode::BAD_REQUEST,
            "PAIR_INVALID_REQUEST",
            "token, device_id, and public_key_spki_b64 are required",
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

    let model = if req.device_model.trim().is_empty() {
        req.device_name.trim()
    } else {
        req.device_model.trim()
    };

    match state.store.pair_single_device(
        req.token.trim(),
        req.device_id.trim(),
        req.device_name.trim(),
        model,
        req.public_key_spki_b64.trim(),
    ) {
        Ok(Ok(())) => {
            state.record_connection_type(&headers);
            let _ = state.store.log_activity(
                "Device paired",
                &format!("Paired {} ({})", req.device_name.trim(), model),
                false,
            );
            (
                StatusCode::OK,
                Json(PairResponse {
                    laptop_name: state.laptop_name,
                    cert_fingerprint: state.cert_fingerprint,
                    paired: true,
                }),
            )
                .into_response()
        }
        Ok(Err("ALREADY_PAIRED")) => json_error(
            StatusCode::CONFLICT,
            "ALREADY_PAIRED",
            "This laptop is already paired with another phone. Uninstall and reinstall Leash on Windows to change phones.",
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

async fn require_signed_request(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let headers: HeaderMap = req.headers().clone();

    let (parts, body) = req.into_parts();
    let bytes: Bytes = match axum::body::to_bytes(body, 256 * 1024).await {
        Ok(b) => b,
        Err(_) => {
            return json_error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "BODY_TOO_LARGE",
                "request body exceeded limit",
            );
        }
    };

    match auth::verify_request(&state.store, &method, &path, &headers, &bytes) {
        Ok(_device_id) => {
            state.record_connection_type(&headers);
            let rebuilt = Request::from_parts(parts, axum::body::Body::from(bytes));
            next.run(rebuilt).await
        }
        Err(err) => {
            let status = match err {
                AuthError::Internal => StatusCode::INTERNAL_SERVER_ERROR,
                _ => StatusCode::UNAUTHORIZED,
            };
            json_error(status, err.code(), err.to_string())
        }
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
    })
}

async fn get_activity(State(state): State<AppState>) -> Response {
    match state.store.list_recent_activity(25) {
        Ok(items) => (StatusCode::OK, Json(serde_json::json!({ "activity": items }))).into_response(),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            "failed to read activity log",
        ),
    }
}

async fn ws_live(
    State(state): State<AppState>,
    headers: HeaderMap,
    ws: Option<WebSocketUpgrade>,
) -> Response {
    if headers.contains_key("x-relay-auth-only") {
        return (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    }
    match ws {
        Some(ws) => ws.on_upgrade(move |socket| handle_live_socket(socket, state.telemetry)),
        None => json_error(
            StatusCode::UPGRADE_REQUIRED,
            "UPGRADE_REQUIRED",
            "WebSocket upgrade required",
        ),
    }
}

async fn handle_live_socket(mut socket: WebSocket, telemetry: TelemetryHub) {
    // Send the most recent sample immediately on connect.
    if let Ok(json) = serde_json::to_string(&telemetry.latest()) {
        if socket.send(Message::Text(json)).await.is_err() {
            return;
        }
    }

    let mut rx = telemetry.subscribe();
    while let Ok(sample) = rx.recv().await {
        if let Ok(json) = serde_json::to_string(&sample) {
            if socket.send(Message::Text(json)).await.is_err() {
                break;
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
        .enqueue(PhotoSource::Manual, "On-demand capture · Notice shown");

    match tokio::time::timeout(std::time::Duration::from_secs(12), rx).await {
        Ok(Ok(CaptureOutcome::Uploaded { photo_id })) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "photo_id": photo_id,
                "notice_shown": true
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
                "camera capture timed out — make sure the LaptopControl tray helper is running and signed in",
            )
        }
    }
}

async fn get_photos(State(state): State<AppState>) -> Response {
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
    match state.photos.read_photo_bytes(&id) {
        Ok(Some(bytes)) => (
            StatusCode::OK,
            [(axum::http::header::CONTENT_TYPE, "image/jpeg")],
            bytes,
        )
            .into_response(),
        Ok(None) => json_error(
            StatusCode::NOT_FOUND,
            "PHOTO_NOT_FOUND",
            format!("photo {id} not found"),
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
    match state.photos.delete_photo(&id) {
        Ok(true) => {
            let _ = state.store.log_activity("Photo deleted", &format!("Removed {id}"), false);
            (StatusCode::OK, Json(serde_json::json!({ "deleted": id }))).into_response()
        }
        Ok(false) => json_error(
            StatusCode::NOT_FOUND,
            "PHOTO_NOT_FOUND",
            format!("photo {id} not found"),
        ),
        Err(_) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            "failed to delete photo",
        ),
    }
}


