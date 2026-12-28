//! Outbound WebSocket relay client connecting `LeashService` to a Cloudflare Worker
//! (`wss://<worker>/relay/agent`) with Durable Object hibernation-friendly text pings,
//! client-presence telemetry gating, sleep/network-change reconnect, and step timing logs.

use crate::telemetry::TelemetryHub;
use axum::body::Body;
use axum::http::{HeaderName, HeaderValue, Method, Request};
use axum::Router;
use base64::Engine;
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;
use tracing::{info, warn};

const BACKOFF_SCHEDULE_SECS: [u64; 4] = [1, 2, 5, 10];
const HEARTBEAT_INTERVAL_SECS: u64 = 25;
const PONG_TIMEOUT_SECS: u64 = 12;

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
    reconnect_now: Arc<Notify>,
}

impl RelayManager {
    pub fn new(data_dir: PathBuf, router: Router, telemetry: TelemetryHub) -> Self {
        let reconnect_now = Arc::new(Notify::new());
        let mgr = Self {
            data_dir: data_dir.clone(),
            router,
            telemetry,
            inner: Arc::new(Mutex::new((None, None))),
            status: Arc::new(Mutex::new(RelayStatusSnapshot {
                state: "idle".to_string(),
                error: None,
            })),
            reconnect_now: reconnect_now.clone(),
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
            self.reconnect_now.clone(),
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

    let start = Instant::now();
    let connect_fut = tokio_tungstenite::connect_async(req);
    match tokio::time::timeout(Duration::from_secs(8), connect_fut).await {
        Ok(Ok((mut ws, _))) => {
            info!(
                elapsed_ms = start.elapsed().as_millis() as u64,
                "Relay probe succeeded"
            );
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
        Err(_) => Err(
            "Timed out reaching the Cloudflare relay (8s). Check the URL and internet connection."
                .to_string(),
        ),
    }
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

pub fn backoff_secs_for_attempt(attempt: usize) -> u64 {
    let idx = attempt.min(BACKOFF_SCHEDULE_SECS.len() - 1);
    BACKOFF_SCHEDULE_SECS[idx]
}

fn current_route_ip() -> Option<String> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:80").ok()?;
    Some(sock.local_addr().ok()?.ip().to_string())
}

pub fn spawn_relay_client(
    cfg: RelayConfig,
    router: Router,
    telemetry: TelemetryHub,
    status: Arc<Mutex<RelayStatusSnapshot>>,
    reconnect_now: Arc<Notify>,
) -> JoinHandle<()> {
    // Spawn lightweight sleep/wake and outbound-route-change watcher (zero network packets).
    let notify_watcher = reconnect_now.clone();
    tokio::spawn(async move {
        let mut last_wall = Utc::now().timestamp();
        let mut last_ip = current_route_ip();
        let mut ticker = tokio::time::interval(Duration::from_secs(3));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        ticker.tick().await;
        loop {
            ticker.tick().await;
            let now_wall = Utc::now().timestamp();
            let now_ip = current_route_ip();
            let wall_jumped = (now_wall - last_wall).abs() > 8;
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

    tokio::spawn(async move {
        let mut attempt: usize = 0;
        loop {
            *status.lock().expect("relay status lock poisoned") = RelayStatusSnapshot {
                state: "connecting".to_string(),
                error: None,
            };
            let started = Instant::now();
            match run_once(&cfg, &router, &telemetry, &status, &reconnect_now).await {
                Ok(connected) => {
                    if connected {
                        attempt = 0;
                    }
                    *status.lock().expect("relay status lock poisoned") = RelayStatusSnapshot {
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
                    *status.lock().expect("relay status lock poisoned") = RelayStatusSnapshot {
                        state: "offline".to_string(),
                        error: Some(msg.clone()),
                    };
                    warn!(
                        retry_in_secs = delay,
                        "Cloudflare relay error: {msg}"
                    );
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
    })
}

async fn run_once(
    cfg: &RelayConfig,
    router: &Router,
    telemetry: &TelemetryHub,
    status: &Arc<Mutex<RelayStatusSnapshot>>,
    reconnect_now: &Arc<Notify>,
) -> anyhow::Result<bool> {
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

    let connect_start = Instant::now();
    let (ws_stream, _) =
        tokio::time::timeout(Duration::from_secs(10), tokio_tungstenite::connect_async(req))
            .await
            .map_err(|_| anyhow::anyhow!("Relay connect timeout (10s)"))??;
    info!(
        relay_connect_ms = connect_start.elapsed().as_millis() as u64,
        "Connected to Cloudflare Worker relay at {base}"
    );
    *status.lock().expect("relay status lock poisoned") = RelayStatusSnapshot {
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
    // Only push live telemetry when at least one phone /live client is connected,
    // allowing the Durable Object to hibernate cleanly when idle.
    let mut active_clients: usize = 0;

    loop {
        tokio::select! {
            _ = reconnect_now.notified() => {
                let _ = write.close().await;
                return Ok(true);
            }
            _ = ping_interval.tick() => {
                // Send text "ping" so Durable Object WebSocket auto-response answers "pong"
                // at the Cloudflare edge without waking the hibernated DO.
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
                                        if let Ok(payload) = serde_json::to_string(&latest) {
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
                                "http_request" => {
                                    let req_start = Instant::now();
                                    let path = msg.path.clone();
                                    let resp = dispatch_local(router.clone(), msg).await;
                                    info!(
                                        path = %path,
                                        status = resp.status,
                                        relay_req_ms = req_start.elapsed().as_millis() as u64,
                                        "Handled relayed request"
                                    );
                                    if let Ok(json) = serde_json::to_string(&resp) {
                                        if write.send(Message::Text(json)).await.is_err() {
                                            break;
                                        }
                                    }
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

async fn dispatch_local(router: Router, t: IncomingMessage) -> TunnelResponse {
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
}
