//! Outbound WebSocket relay client connecting `agent-service` to a Cloudflare Worker
//! (`wss://<worker>/relay/agent`) with live status reporting and pre-save verification.

use crate::telemetry::TelemetryHub;
use axum::body::Body;
use axum::http::{HeaderName, HeaderValue, Method, Request};
use axum::Router;
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;
use tracing::{info, warn};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RelayConfig {
    pub relay_url: String,
    #[serde(default)]
    pub relay_token: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RelayStatusSnapshot {
    pub state: String, // "idle" | "connecting" | "connected" | "offline"
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct RelayManager {
    data_dir: PathBuf,
    router: Router,
    telemetry: TelemetryHub,
    inner: Arc<Mutex<(Option<String>, Option<JoinHandle<()>>)>>,
    status: Arc<Mutex<RelayStatusSnapshot>>,
}

impl RelayManager {
    pub fn new(data_dir: PathBuf, router: Router, telemetry: TelemetryHub) -> Self {
        let mgr = Self {
            data_dir: data_dir.clone(),
            router,
            telemetry,
            inner: Arc::new(Mutex::new((None, None))),
            status: Arc::new(Mutex::new(RelayStatusSnapshot {
                state: "idle".to_string(),
                error: None,
            })),
        };
        if let Some(cfg) = load_relay_config(&data_dir) {
            mgr.apply_config(cfg);
        }
        mgr
    }

    pub fn current_url(&self) -> Option<String> {
        self.inner.lock().expect("relay lock poisoned").0.clone()
    }

    pub fn status(&self) -> RelayStatusSnapshot {
        self.status.lock().expect("relay status lock poisoned").clone()
    }

    pub fn save_and_connect(&self, cfg: RelayConfig) -> anyhow::Result<()> {
        let cleaned_url = cfg.relay_url.trim().trim_end_matches('/').to_string();
        let path = self.data_dir.join("relay.json");
        if cleaned_url.is_empty() {
            let _ = std::fs::remove_file(&path);
            let mut guard = self.inner.lock().expect("relay lock poisoned");
            if let Some(handle) = guard.1.take() {
                handle.abort();
            }
            guard.0 = None;
            *self.status.lock().expect("relay status lock poisoned") = RelayStatusSnapshot {
                state: "idle".to_string(),
                error: None,
            };
            return Ok(());
        }

        let clean_cfg = RelayConfig {
            relay_url: cleaned_url,
            relay_token: cfg.relay_token.trim().to_string(),
        };
        let json = serde_json::to_string_pretty(&clean_cfg)?;
        std::fs::write(&path, json)?;
        self.apply_config(clean_cfg);
        Ok(())
    }

    fn apply_config(&self, cfg: RelayConfig) {
        let mut guard = self.inner.lock().expect("relay lock poisoned");
        if let Some(old) = guard.1.take() {
            old.abort();
        }
        let url_copy = cfg.relay_url.clone();
        info!("Cloudflare Worker relay configured: {url_copy}");
        *self.status.lock().expect("relay status lock poisoned") = RelayStatusSnapshot {
            state: "connecting".to_string(),
            error: None,
        };
        let handle = spawn_relay_client(
            cfg,
            self.router.clone(),
            self.telemetry.clone(),
            self.status.clone(),
        );
        guard.0 = Some(url_copy);
        guard.1 = Some(handle);
    }
}

/// Real pre-save connectivity & token verification against the Cloudflare Worker relay.
pub async fn probe_relay(relay_url: &str, relay_token: &str) -> Result<(), String> {
    let base = relay_url.trim().trim_end_matches('/');
    if !base.starts_with("https://") && !base.starts_with("http://") {
        return Err("Relay URL must start with https://".to_string());
    }
    let ws_base = base
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1);
    let ws_url = format!("{ws_base}/relay/agent");

    let mut req = ws_url
        .into_client_request()
        .map_err(|e| format!("Invalid relay URL: {e}"))?;
    if !relay_token.trim().is_empty() {
        let val = HeaderValue::from_str(relay_token.trim())
            .map_err(|_| "Relay token contains invalid characters".to_string())?;
        req.headers_mut().insert("X-Relay-Token", val);
    }

    let connect_fut = tokio_tungstenite::connect_async(req);
    match tokio::time::timeout(std::time::Duration::from_secs(8), connect_fut).await {
        Ok(Ok((mut ws, _))) => {
            let _ = ws.close(None).await;
            Ok(())
        }
        Ok(Err(err)) => {
            let msg = err.to_string();
            if msg.contains("401") || msg.contains("403") {
                Err("Relay rejected the token (HTTP 401). Check your RELAY_TOKEN and try again.".to_string())
            } else {
                Err(format!("Could not reach relay: {msg}"))
            }
        }
        Err(_) => Err("Timed out reaching the Cloudflare relay (8s). Check the URL and internet connection.".to_string()),
    }
}

#[derive(Debug, Deserialize)]
struct TunnelRequest {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body_b64: String,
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
    if let Ok(url) = std::env::var("LAPTOPCONTROL_RELAY_URL") {
        let trimmed = url.trim().to_string();
        if !trimmed.is_empty() {
            let token = std::env::var("LAPTOPCONTROL_RELAY_TOKEN").unwrap_or_default();
            return Some(RelayConfig {
                relay_url: trimmed,
                relay_token: token,
            });
        }
    }

    let file_path = data_dir.join("relay.json");
    if let Ok(text) = std::fs::read_to_string(&file_path) {
        if let Ok(cfg) = serde_json::from_str::<RelayConfig>(&text) {
            if !cfg.relay_url.trim().is_empty() {
                return Some(cfg);
            }
        }
    }
    None
}

pub fn spawn_relay_client(
    cfg: RelayConfig,
    router: Router,
    telemetry: TelemetryHub,
    status: Arc<Mutex<RelayStatusSnapshot>>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut backoff_secs = 2u64;
        loop {
            *status.lock().expect("relay status lock poisoned") = RelayStatusSnapshot {
                state: "connecting".to_string(),
                error: None,
            };
            match run_once(&cfg, &router, &telemetry, &status).await {
                Ok(()) => {
                    backoff_secs = 2;
                    *status.lock().expect("relay status lock poisoned") = RelayStatusSnapshot {
                        state: "offline".to_string(),
                        error: Some("Relay disconnected; reconnecting…".to_string()),
                    };
                    warn!("Cloudflare relay disconnected; reconnecting in {backoff_secs}s");
                }
                Err(err) => {
                    let msg = err.to_string();
                    *status.lock().expect("relay status lock poisoned") = RelayStatusSnapshot {
                        state: "offline".to_string(),
                        error: Some(msg.clone()),
                    };
                    warn!("Cloudflare relay error: {msg}; retrying in {backoff_secs}s");
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(backoff_secs)).await;
            backoff_secs = (backoff_secs * 2).min(30);
        }
    })
}

async fn run_once(
    cfg: &RelayConfig,
    router: &Router,
    telemetry: &TelemetryHub,
    status: &Arc<Mutex<RelayStatusSnapshot>>,
) -> anyhow::Result<()> {
    let base = cfg.relay_url.trim().trim_end_matches('/');
    let ws_base = base
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1);
    let ws_url = format!("{ws_base}/relay/agent");

    let mut req = ws_url.into_client_request()?;
    if !cfg.relay_token.trim().is_empty() {
        req.headers_mut().insert(
            "X-Relay-Token",
            HeaderValue::from_str(cfg.relay_token.trim())?,
        );
    }

    let (ws_stream, _) = tokio_tungstenite::connect_async(req).await?;
    info!("Connected to Cloudflare Worker relay at {base}");
    *status.lock().expect("relay status lock poisoned") = RelayStatusSnapshot {
        state: "connected".to_string(),
        error: None,
    };

    let (mut write, mut read) = ws_stream.split();
    let mut rx = telemetry.subscribe();
    let mut ping_interval = tokio::time::interval(std::time::Duration::from_secs(20));
    ping_interval.tick().await;

    loop {
        tokio::select! {
            _ = ping_interval.tick() => {
                if write.send(Message::Ping(Vec::new())).await.is_err() {
                    break;
                }
            }
            sample = rx.recv() => {
                if let Ok(s) = sample {
                    if let Ok(payload) = serde_json::to_string(&s) {
                        let envelope = serde_json::json!({
                            "type": "telemetry",
                            "payload": payload,
                        })
                        .to_string();
                        if write.send(Message::Text(envelope)).await.is_err() {
                            break;
                        }
                    }
                }
            }
            incoming = read.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(tunnel_req) = serde_json::from_str::<TunnelRequest>(&text) {
                            if tunnel_req.kind == "http_request" {
                                let resp = dispatch_local(router.clone(), tunnel_req).await;
                                if let Ok(json) = serde_json::to_string(&resp) {
                                    if write.send(Message::Text(json)).await.is_err() {
                                        break;
                                    }
                                }
                            }
                        }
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

    Ok(())
}

async fn dispatch_local(router: Router, t: TunnelRequest) -> TunnelResponse {
    let method = Method::from_bytes(t.method.as_bytes()).unwrap_or(Method::GET);
    let body_bytes = base64::engine::general_purpose::STANDARD
        .decode(t.body_b64.trim())
        .unwrap_or_default();

    let mut builder = Request::builder().method(method).uri(&t.path);
    for (k, v) in &t.headers {
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(k.as_bytes()),
            HeaderValue::from_str(v),
        ) {
            builder = builder.header(name, val);
        }
    }
    // Tag relayed requests so agent-service can report connection type accurately.
    builder = builder.header("x-via-relay", "1");

    let req = match builder.body(Body::from(body_bytes)) {
        Ok(r) => r,
        Err(err) => {
            return TunnelResponse {
                kind: "http_response",
                id: t.id,
                status: 400,
                headers: HashMap::from([("Content-Type".to_string(), "application/json".to_string())]),
                body_b64: base64::engine::general_purpose::STANDARD.encode(
                    serde_json::json!({ "code": "BAD_REQUEST", "message": err.to_string() })
                        .to_string(),
                ),
            };
        }
    };

    let resp = match router.oneshot(req).await {
        Ok(r) => r,
        Err(never) => match never {},
    };

    let status = resp.status().as_u16();
    let mut headers = HashMap::new();
    for (name, val) in resp.headers() {
        if let Ok(v) = val.to_str() {
            headers.insert(name.as_str().to_string(), v.to_string());
        }
    }
    let bytes = resp
        .into_body()
        .collect()
        .await
        .map(|c| c.to_bytes())
        .unwrap_or_default();

    TunnelResponse {
        kind: "http_response",
        id: t.id,
        status,
        headers,
        body_b64: base64::engine::general_purpose::STANDARD.encode(bytes),
    }
}
