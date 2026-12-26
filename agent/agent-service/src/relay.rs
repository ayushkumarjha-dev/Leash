//! Outbound WebSocket relay client connecting `agent-service` to a Cloudflare Worker
//! (`wss://<worker>/relay/agent`) so Android can reach the laptop from anywhere
//! without Tailscale or router port forwarding.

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

#[derive(Clone)]
pub struct RelayManager {
    data_dir: PathBuf,
    router: Router,
    telemetry: TelemetryHub,
    inner: Arc<Mutex<(Option<String>, Option<JoinHandle<()>>)>>,
}

impl RelayManager {
    pub fn new(data_dir: PathBuf, router: Router, telemetry: TelemetryHub) -> Self {
        let mgr = Self {
            data_dir: data_dir.clone(),
            router,
            telemetry,
            inner: Arc::new(Mutex::new((None, None))),
        };
        if let Some(cfg) = load_relay_config(&data_dir) {
            mgr.apply_config(cfg);
        }
        mgr
    }

    pub fn current_url(&self) -> Option<String> {
        self.inner.lock().expect("relay lock poisoned").0.clone()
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
        let handle = spawn_relay_client(cfg, self.router.clone(), self.telemetry.clone());
        guard.0 = Some(url_copy);
        guard.1 = Some(handle);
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

pub fn spawn_relay_client(cfg: RelayConfig, router: Router, telemetry: TelemetryHub) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut backoff_secs = 2u64;
        loop {
            match run_once(&cfg, &router, &telemetry).await {
                Ok(()) => {
                    backoff_secs = 2;
                    warn!("Cloudflare relay disconnected; reconnecting in {backoff_secs}s");
                }
                Err(err) => {
                    warn!("Cloudflare relay error: {err}; retrying in {backoff_secs}s");
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(backoff_secs)).await;
            backoff_secs = (backoff_secs * 2).min(30);
        }
    })
}

async fn run_once(cfg: &RelayConfig, router: &Router, telemetry: &TelemetryHub) -> anyhow::Result<()> {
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

    let req = match builder.body(Body::from(body_bytes)) {
        Ok(r) => r,
        Err(err) => {
            return TunnelResponse {
                kind: "http_response",
                id: t.id,
                status: 400,
                headers: HashMap::from([("Content-Type".to_string(), "application/json".to_string())]),
                body_b64: base64::engine::general_purpose::STANDARD.encode(
                    serde_json::json!({"code":"BAD_REQUEST","message":err.to_string()}).to_string(),
                ),
            };
        }
    };

    match router.oneshot(req).await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let mut out_headers = HashMap::new();
            for (k, v) in resp.headers() {
                if let Ok(vs) = v.to_str() {
                    out_headers.insert(k.to_string(), vs.to_string());
                }
            }
            let bytes = resp
                .into_body()
                .collect()
                .await
                .map(|c| c.to_bytes().to_vec())
                .unwrap_or_default();
            TunnelResponse {
                kind: "http_response",
                id: t.id,
                status,
                headers: out_headers,
                body_b64: base64::engine::general_purpose::STANDARD.encode(bytes),
            }
        }
        Err(_) => TunnelResponse {
            kind: "http_response",
            id: t.id,
            status: 500,
            headers: HashMap::from([("Content-Type".to_string(), "application/json".to_string())]),
            body_b64: base64::engine::general_purpose::STANDARD
                .encode(br#"{"code":"INTERNAL_ERROR","message":"relay dispatch failed"}"#),
        },
    }
}
