use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

const DEFAULT_IPC_PORT: u16 = 8444;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HelperDeviceView {
    pub device_id: String,
    pub device_name: String,
    pub last_seen: i64,
    pub key_preview: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ActivityEntryDto {
    pub id: i64,
    pub title: String,
    pub detail: String,
    pub timestamp: i64,
    pub is_alert: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BatteryDto {
    pub percent: u8,
    pub is_charging: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TelemetryDto {
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub battery: Option<BatteryDto>,
    pub temperature_celsius: Option<f32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ScheduledPowerDto {
    pub action: String,
    pub execute_at_unix: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HelperStateDto {
    pub laptop_name: String,
    pub cert_fingerprint: String,
    pub local_address: String,
    pub relay_url: Option<String>,
    pub paused: bool,
    pub camera_enabled: bool,
    pub qr_payload: String,
    pub qr_expires_at: i64,
    pub paired_devices: Vec<HelperDeviceView>,
    pub scheduled_power: Option<ScheduledPowerDto>,
    pub recent_activity: Vec<ActivityEntryDto>,
    pub telemetry: TelemetryDto,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PendingCaptureDto {
    pub request_id: String,
    pub source: String,
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
struct PendingCaptureResponse {
    pub job: Option<PendingCaptureDto>,
    #[serde(default)]
    pub lock_screen: bool,
}

#[derive(Clone)]
pub struct IpcClient {
    base_url: String,
    agent: ureq::Agent,
}

impl IpcClient {
    pub fn new() -> Self {
        let port: u16 = std::env::var("LAPTOPCONTROL_IPC_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(DEFAULT_IPC_PORT);
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_millis(2000))
            .build();
        Self {
            base_url: format!("http://127.0.0.1:{port}"),
            agent,
        }
    }

    fn read_token() -> Option<String> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(program_data) = std::env::var("PROGRAMDATA") {
            candidates.push(PathBuf::from(program_data).join("LaptopControl").join("helper.token"));
        }
        candidates.push(PathBuf::from("data").join("helper.token"));
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("data").join("helper.token"));
            }
        }
        for path in candidates {
            if let Ok(tok) = std::fs::read_to_string(&path) {
                let trimmed = tok.trim().to_string();
                if !trimmed.is_empty() {
                    return Some(trimmed);
                }
            }
        }
        None
    }

    fn auth_header() -> Result<String, String> {
        let tok = Self::read_token()
            .ok_or_else(|| "helper.token not found (start Leash Windows Service first)".to_string())?;
        Ok(format!("Bearer {tok}"))
    }

    pub fn fetch_state(&self) -> Result<HelperStateDto, String> {
        let auth = Self::auth_header()?;
        let resp = self
            .agent
            .get(&format!("{}/internal/state", self.base_url))
            .set("Authorization", &auth)
            .call()
            .map_err(|e| format!("service unreachable: {e}"))?;
        resp.into_json::<HelperStateDto>()
            .map_err(|e| format!("invalid state JSON: {e}"))
    }

    pub fn refresh_pairing(&self) -> Result<(), String> {
        let auth = Self::auth_header()?;
        self.agent
            .post(&format!("{}/internal/pairing/refresh", self.base_url))
            .set("Authorization", &auth)
            .send_json(serde_json::json!({}))
            .map_err(|e| format!("refresh QR failed: {e}"))?;
        Ok(())
    }

    pub fn revoke_device(&self, device_id: &str) -> Result<(), String> {
        let auth = Self::auth_header()?;
        self.agent
            .post(&format!("{}/internal/devices/{device_id}/revoke", self.base_url))
            .set("Authorization", &auth)
            .send_json(serde_json::json!({}))
            .map_err(|e| format!("revoke failed: {e}"))?;
        Ok(())
    }

    pub fn update_settings(&self, paused: Option<bool>, camera_enabled: Option<bool>) -> Result<(), String> {
        let auth = Self::auth_header()?;
        let mut body = serde_json::Map::new();
        if let Some(p) = paused {
            body.insert("paused".into(), serde_json::Value::Bool(p));
        }
        if let Some(c) = camera_enabled {
            body.insert("camera_enabled".into(), serde_json::Value::Bool(c));
        }
        self.agent
            .post(&format!("{}/internal/settings", self.base_url))
            .set("Authorization", &auth)
            .send_json(serde_json::Value::Object(body))
            .map_err(|e| format!("settings update failed: {e}"))?;
        Ok(())
    }

    pub fn update_relay(&self, relay_url: &str, relay_token: &str) -> Result<(), String> {
        let auth = Self::auth_header()?;
        self.agent
            .post(&format!("{}/internal/relay", self.base_url))
            .set("Authorization", &auth)
            .send_json(serde_json::json!({
                "relay_url": relay_url,
                "relay_token": relay_token,
            }))
            .map_err(|e| format!("relay update failed: {e}"))?;
        Ok(())
    }

    pub fn poll_pending_camera(&self) -> Result<(Option<PendingCaptureDto>, bool), String> {
        let auth = Self::auth_header()?;
        let resp = self
            .agent
            .get(&format!("{}/internal/camera-pending", self.base_url))
            .set("Authorization", &auth)
            .call()
            .map_err(|e| e.to_string())?;
        let parsed = resp
            .into_json::<PendingCaptureResponse>()
            .map_err(|e| e.to_string())?;
        Ok((parsed.job, parsed.lock_screen))
    }

    pub fn upload_photo(
        &self,
        request_id: &str,
        source: &str,
        note: &str,
        notice_shown: bool,
        jpeg_bytes: &[u8],
    ) -> Result<(), String> {
        use base64::Engine;
        let auth = Self::auth_header()?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(jpeg_bytes);
        self.agent
            .post(&format!("{}/internal/camera-upload", self.base_url))
            .set("Authorization", &auth)
            .send_json(serde_json::json!({
                "request_id": request_id,
                "source": source,
                "note": note,
                "notice_shown": notice_shown,
                "image_base64": b64,
            }))
            .map_err(|e| format!("photo upload failed: {e}"))?;
        Ok(())
    }

    pub fn report_camera_failed(&self, request_id: &str, reason: &str) -> Result<(), String> {
        let auth = Self::auth_header()?;
        self.agent
            .post(&format!("{}/internal/camera-failed", self.base_url))
            .set("Authorization", &auth)
            .send_json(serde_json::json!({
                "request_id": request_id,
                "reason": reason,
            }))
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
