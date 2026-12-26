//! Loopback HTTP client for `agent-service` (`http://127.0.0.1:8444/internal/*`).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

const DEFAULT_IPC_PORT: u16 = 8444;

#[derive(Debug, Clone, Deserialize)]
pub struct HelperDeviceView {
    pub device_id: String,
    pub device_name: String,
    #[serde(default)]
    pub device_model: String,
    #[serde(default)]
    pub paired_at: i64,
    pub last_seen: i64,
    pub key_preview: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ActivityEntryDto {
    pub id: i64,
    pub title: String,
    pub detail: String,
    #[allow(dead_code)]
    pub timestamp: i64,
    #[allow(dead_code)]
    pub is_alert: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HelperStateDto {
    pub laptop_name: String,
    #[serde(default)]
    pub relay_url: Option<String>,
    #[serde(default)]
    pub relay_status: String,
    #[serde(default)]
    pub relay_error: Option<String>,
    #[serde(default)]
    pub connection_type: String,
    #[serde(default)]
    pub terms_accepted: bool,
    #[serde(default)]
    pub pin_set: bool,
    #[serde(default)]
    pub setup_complete: bool,
    #[serde(default)]
    pub pin_failed_attempts: u32,
    #[serde(default)]
    pub pin_locked_until: i64,
    pub paused: bool,
    pub qr_payload: String,
    pub qr_expires_at: i64,
    pub paired_devices: Vec<HelperDeviceView>,
    pub recent_activity: Vec<ActivityEntryDto>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PinVerifyDto {
    pub ok: bool,
    pub failed_attempts: u32,
    pub locked_until_unix: i64,
    pub retry_after_secs: i64,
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

#[derive(Debug, Serialize)]
struct SetupRelayAndPinBody {
    relay_url: String,
    relay_token: String,
    pin: String,
}

#[derive(Debug, Serialize)]
struct VerifyPinBody {
    pin: String,
}

#[derive(Debug, Serialize)]
struct UploadPhotoBody {
    request_id: String,
    source: String,
    note: String,
    notice_shown: bool,
    image_base64: String,
}

#[derive(Debug, Serialize)]
struct CameraFailedBody {
    request_id: String,
    reason: String,
}

#[derive(Debug, Serialize)]
struct UpdateSettingsBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    paused: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    camera_enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct ErrorEnvelope {
    message: Option<String>,
}

#[derive(Clone)]
pub struct IpcClient {
    base_url: String,
    agent: ureq::Agent,
    long_agent: ureq::Agent,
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
        let long_agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(12))
            .build();
        Self {
            base_url: format!("http://127.0.0.1:{port}"),
            agent,
            long_agent,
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
            if let Ok(text) = std::fs::read_to_string(&path) {
                let trimmed = text.trim().to_string();
                if !trimmed.is_empty() {
                    return Some(trimmed);
                }
            }
        }
        None
    }

    fn extract_error(err: ureq::Error, fallback: &str) -> String {
        match err {
            ureq::Error::Status(_, resp) => {
                if let Ok(text) = resp.into_string() {
                    if let Ok(parsed) = serde_json::from_str::<ErrorEnvelope>(&text) {
                        if let Some(msg) = parsed.message.filter(|m| !m.trim().is_empty()) {
                            return msg;
                        }
                    }
                    if !text.trim().is_empty() {
                        return text.trim().to_string();
                    }
                }
                fallback.to_string()
            }
            ureq::Error::Transport(t) => format!("{fallback}: {t}"),
        }
    }

    pub fn fetch_state(&self) -> Result<HelperStateDto, String> {
        let token = Self::read_token()
            .ok_or_else(|| "Background service token not found. Make sure Leash is installed and running.".to_string())?;
        let resp = self
            .agent
            .get(&format!("{}/internal/state", self.base_url))
            .set("X-Helper-Token", &token)
            .call()
            .map_err(|e| Self::extract_error(e, "Cannot reach the Leash background service"))?;
        resp.into_json::<HelperStateDto>()
            .map_err(|e| format!("Invalid response from Leash background service: {e}"))
    }

    pub fn accept_terms(&self) -> Result<(), String> {
        let token = Self::read_token().ok_or_else(|| "Background service token not found.".to_string())?;
        self.agent
            .post(&format!("{}/internal/setup/terms", self.base_url))
            .set("X-Helper-Token", &token)
            .call()
            .map_err(|e| Self::extract_error(e, "Could not save terms acceptance"))?;
        Ok(())
    }

    pub fn setup_relay_and_pin(
        &self,
        relay_url: &str,
        relay_token: &str,
        pin: &str,
    ) -> Result<(), String> {
        let token = Self::read_token().ok_or_else(|| "Background service token not found.".to_string())?;
        let body = SetupRelayAndPinBody {
            relay_url: relay_url.to_string(),
            relay_token: relay_token.to_string(),
            pin: pin.to_string(),
        };
        self.long_agent
            .post(&format!("{}/internal/setup/relay-and-pin", self.base_url))
            .set("X-Helper-Token", &token)
            .send_json(body)
            .map_err(|e| Self::extract_error(e, "Relay verification failed"))?;
        Ok(())
    }

    pub fn verify_pin(&self, pin: &str) -> Result<PinVerifyDto, String> {
        let token = Self::read_token().ok_or_else(|| "Background service token not found.".to_string())?;
        let body = VerifyPinBody {
            pin: pin.to_string(),
        };
        match self
            .agent
            .post(&format!("{}/internal/pin/verify", self.base_url))
            .set("X-Helper-Token", &token)
            .send_json(body)
        {
            Ok(resp) => resp
                .into_json::<PinVerifyDto>()
                .map_err(|e| format!("Invalid PIN verification response: {e}")),
            Err(ureq::Error::Status(401, resp)) | Err(ureq::Error::Status(429, resp)) => resp
                .into_json::<PinVerifyDto>()
                .map_err(|e| format!("Invalid PIN verification response: {e}")),
            Err(err) => Err(Self::extract_error(err, "Could not verify PIN")),
        }
    }

    pub fn refresh_pairing(&self) -> Result<(), String> {
        let token = Self::read_token().ok_or_else(|| "Background service token not found.".to_string())?;
        self.agent
            .post(&format!("{}/internal/pairing/refresh", self.base_url))
            .set("X-Helper-Token", &token)
            .call()
            .map_err(|e| Self::extract_error(e, "Could not refresh QR code"))?;
        Ok(())
    }

    pub fn update_settings(
        &self,
        paused: Option<bool>,
        camera_enabled: Option<bool>,
    ) -> Result<(), String> {
        let token = Self::read_token().ok_or_else(|| "Background service token not found.".to_string())?;
        let body = UpdateSettingsBody {
            paused,
            camera_enabled,
        };
        self.agent
            .post(&format!("{}/internal/settings", self.base_url))
            .set("X-Helper-Token", &token)
            .send_json(body)
            .map_err(|e| Self::extract_error(e, "Settings update failed"))?;
        Ok(())
    }

    pub fn fetch_pending_capture(&self) -> Result<(Option<PendingCaptureDto>, bool), String> {
        let token = Self::read_token().ok_or_else(|| "helper.token not found".to_string())?;
        let resp = self
            .agent
            .get(&format!("{}/internal/camera/pending", self.base_url))
            .set("X-Helper-Token", &token)
            .call()
            .map_err(|e| format!("pending camera poll failed: {e}"))?;
        let parsed = resp
            .into_json::<PendingCaptureResponse>()
            .map_err(|e| format!("invalid pending capture response: {e}"))?;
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
        let token = Self::read_token().ok_or_else(|| "helper.token not found".to_string())?;
        let body = UploadPhotoBody {
            request_id: request_id.to_string(),
            source: source.to_string(),
            note: note.to_string(),
            notice_shown,
            image_base64: base64::engine::general_purpose::STANDARD.encode(jpeg_bytes),
        };
        self.agent
            .post(&format!("{}/internal/camera/upload", self.base_url))
            .set("X-Helper-Token", &token)
            .send_json(body)
            .map_err(|e| format!("photo upload failed: {e}"))?;
        Ok(())
    }

    pub fn report_camera_failed(&self, request_id: &str, reason: &str) -> Result<(), String> {
        let token = Self::read_token().ok_or_else(|| "helper.token not found".to_string())?;
        let body = CameraFailedBody {
            request_id: request_id.to_string(),
            reason: reason.to_string(),
        };
        self.agent
            .post(&format!("{}/internal/camera/failed", self.base_url))
            .set("X-Helper-Token", &token)
            .send_json(body)
            .map_err(|e| format!("failed to report camera error: {e}"))?;
        Ok(())
    }
}
