//! Loopback HTTP client for `agent-service` (`http://127.0.0.1:8444/internal/*`).
//! Enforces zero redirects, bounded response bodies, known-folder ProgramData resolution,
//! sanitized error messages, in-memory unlock token forwarding, and secret zeroization.

use crate::platform;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

const DEFAULT_IPC_PORT: u16 = 8444;
pub const MAX_IPC_BYTES: u64 = 2 * 1024 * 1024; // 2 MiB hard response cap

#[derive(Debug, Clone, Deserialize)]
pub struct HelperDeviceView {
    pub device_name: String,
    #[serde(default)]
    pub device_model: String,
    pub last_seen: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ActivityEntryDto {
    pub id: i64,
    pub title: String,
    pub detail: String,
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
    #[serde(default)]
    pub camera_enabled: bool,
    #[serde(default)]
    pub qr_payload: String,
    #[serde(default)]
    pub qr_expires_at: i64,
    #[serde(default)]
    pub paired_devices: Vec<HelperDeviceView>,
    #[serde(default)]
    pub recent_activity: Vec<ActivityEntryDto>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PinVerifyDto {
    pub ok: bool,
    pub failed_attempts: u32,
    pub locked_until_unix: i64,
    pub retry_after_secs: i64,
    #[serde(default)]
    pub unlock_token: Option<String>,
}

impl Drop for PinVerifyDto {
    fn drop(&mut self) {
        if let Some(tok) = self.unlock_token.as_mut() {
            platform::zeroize_string(tok);
        }
    }
}

#[derive(Debug, Deserialize)]
struct SetupRelayAndPinResponse {
    #[serde(default)]
    unlock_token: Option<String>,
}

impl Drop for SetupRelayAndPinResponse {
    fn drop(&mut self) {
        if let Some(tok) = self.unlock_token.as_mut() {
            platform::zeroize_string(tok);
        }
    }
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

impl Drop for SetupRelayAndPinBody {
    fn drop(&mut self) {
        platform::zeroize_string(&mut self.relay_token);
        platform::zeroize_string(&mut self.pin);
    }
}

#[derive(Debug, Serialize)]
struct VerifyPinBody {
    pin: String,
}

impl Drop for VerifyPinBody {
    fn drop(&mut self) {
        platform::zeroize_string(&mut self.pin);
    }
}

#[derive(Debug, Serialize)]
struct UploadPhotoBody {
    request_id: String,
    source: String,
    note: String,
    notice_shown: bool,
    image_base64: String,
}

impl Drop for UploadPhotoBody {
    fn drop(&mut self) {
        platform::zeroize_string(&mut self.image_base64);
    }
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

pub struct IpcClient {
    base_url: String,
    agent: ureq::Agent,
    long_agent: ureq::Agent,
    unlock_token: Option<String>,
    #[cfg(test)]
    token_override: Option<String>,
}

impl Drop for IpcClient {
    fn drop(&mut self) {
        self.clear_unlock_token();
        #[cfg(test)]
        if let Some(tok) = self.token_override.as_mut() {
            platform::zeroize_string(tok);
        }
    }
}

impl IpcClient {
    pub fn new() -> Self {
        let port = if cfg!(debug_assertions) {
            std::env::var("LAPTOPCONTROL_IPC_PORT")
                .ok()
                .and_then(|p| p.parse::<u16>().ok())
                .filter(|&p| p > 0)
                .unwrap_or(DEFAULT_IPC_PORT)
        } else {
            DEFAULT_IPC_PORT
        };
        let agent = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout(Duration::from_millis(2000))
            .build();
        let long_agent = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout(Duration::from_secs(12))
            .build();
        Self {
            base_url: format!("http://127.0.0.1:{port}"),
            agent,
            long_agent,
            unlock_token: None,
            #[cfg(test)]
            token_override: None,
        }
    }

    #[cfg(test)]
    fn with_base_url_and_token(base_url: String, token: String) -> Self {
        let agent = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout(Duration::from_millis(2000))
            .build();
        let long_agent = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout(Duration::from_secs(5))
            .build();
        Self {
            base_url,
            agent,
            long_agent,
            unlock_token: None,
            token_override: Some(token),
        }
    }

    /// Zeroizes and discards the in-memory PIN unlock session token.
    pub fn clear_unlock_token(&mut self) {
        if let Some(tok) = self.unlock_token.as_mut() {
            platform::zeroize_string(tok);
        }
        self.unlock_token = None;
    }

    fn set_unlock_token(&mut self, token: Option<String>) {
        self.clear_unlock_token();
        if let Some(mut tok) = token {
            let trimmed = tok.trim().to_string();
            platform::zeroize_string(&mut tok);
            if !trimmed.is_empty() {
                self.unlock_token = Some(trimmed);
            }
        }
    }

    #[cfg(test)]
    pub fn has_unlock_token(&self) -> bool {
        self.unlock_token.is_some()
    }

    fn read_token(&self) -> Option<String> {
        #[cfg(test)]
        if let Some(tok) = &self.token_override {
            return Some(tok.clone());
        }

        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(program_data) = resolve_program_data_dir() {
            candidates.push(program_data.join("LaptopControl").join("helper.token"));
        }

        // Only permit env/relative fallbacks during debug development builds (`SEC-28`).
        if cfg!(debug_assertions) {
            if let Ok(program_data) = std::env::var("PROGRAMDATA") {
                candidates.push(
                    PathBuf::from(program_data)
                        .join("LaptopControl")
                        .join("helper.token"),
                );
            }
            candidates.push(PathBuf::from("data").join("helper.token"));
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    candidates.push(dir.join("data").join("helper.token"));
                }
            }
        }

        for path in candidates {
            if let Ok(mut text) = std::fs::read_to_string(&path) {
                let trimmed = text.trim().to_string();
                platform::zeroize_string(&mut text);
                if !trimmed.is_empty() {
                    return Some(trimmed);
                }
            }
        }
        None
    }

    fn apply_auth(&self, req: ureq::Request, helper_token: &str, include_unlock: bool) -> ureq::Request {
        let req = req.set("X-Helper-Token", helper_token);
        if include_unlock {
            if let Some(unlock) = &self.unlock_token {
                return req.set("X-Unlock-Token", unlock);
            }
        }
        req
    }

    fn extract_error(err: ureq::Error, fallback: &str) -> String {
        match err {
            ureq::Error::Status(status, resp) => {
                // Redirect responses (3xx) are blocked because redirects(0) is enforced.
                if (300..400).contains(&status) {
                    return "Unexpected redirect from the background service was blocked for security.".to_string();
                }
                if let Ok(text) = read_bounded_string(resp, 64 * 1024) {
                    if let Ok(parsed) = serde_json::from_str::<ErrorEnvelope>(&text) {
                        if let Some(msg) = parsed.message.filter(|m| !m.trim().is_empty()) {
                            return platform::sanitize_user_error(&msg);
                        }
                    }
                    if !text.trim().is_empty() {
                        return platform::sanitize_user_error(&text);
                    }
                }
                match status {
                    401 => "Your session is locked or expired. Enter your 6-digit PIN to continue.".to_string(),
                    429 => "Too many requests. Please wait a moment and try again.".to_string(),
                    _ => fallback.to_string(),
                }
            }
            ureq::Error::Transport(t) => platform::sanitize_user_error(&format!("{fallback}: {t}")),
        }
    }

    pub fn fetch_state(&self) -> Result<HelperStateDto, String> {
        let mut token = self.read_token().ok_or_else(|| {
            "Background service credentials could not be found. Make sure Leash is installed and running.".to_string()
        })?;
        let req = self.apply_auth(
            self.agent.get(&format!("{}/internal/state", self.base_url)),
            &token,
            true,
        );
        let res = req.call();
        platform::zeroize_string(&mut token);
        let resp = ensure_no_redirect(
            res.map_err(|e| Self::extract_error(e, "Cannot reach the Leash background service"))?,
        )?;
        read_bounded_json::<HelperStateDto>(resp, MAX_IPC_BYTES)
            .map_err(|e| platform::sanitize_user_error(&e))
    }

    pub fn accept_terms(&self) -> Result<(), String> {
        let mut token = self
            .read_token()
            .ok_or_else(|| "Background service credentials could not be found.".to_string())?;
        let res = self
            .apply_auth(
                self.agent
                    .post(&format!("{}/internal/setup/terms", self.base_url)),
                &token,
                false,
            )
            .call();
        platform::zeroize_string(&mut token);
        let _ = ensure_no_redirect(
            res.map_err(|e| Self::extract_error(e, "Could not save terms acceptance"))?,
        )?;
        Ok(())
    }

    pub fn setup_relay_and_pin(
        &mut self,
        relay_url: &str,
        relay_token: &str,
        pin: &str,
    ) -> Result<(), String> {
        let mut token = self
            .read_token()
            .ok_or_else(|| "Background service credentials could not be found.".to_string())?;
        let body = SetupRelayAndPinBody {
            relay_url: relay_url.to_string(),
            relay_token: relay_token.to_string(),
            pin: pin.to_string(),
        };
        let res = self
            .apply_auth(
                self.long_agent
                    .post(&format!("{}/internal/setup/relay-and-pin", self.base_url)),
                &token,
                false,
            )
            .send_json(&body);
        platform::zeroize_string(&mut token);
        drop(body);
        let resp = ensure_no_redirect(
            res.map_err(|e| Self::extract_error(e, "Relay verification failed"))?,
        )?;
        if let Ok(mut parsed) = read_bounded_json::<SetupRelayAndPinResponse>(resp, MAX_IPC_BYTES) {
            if parsed.unlock_token.is_some() {
                self.set_unlock_token(parsed.unlock_token.take());
            }
        }
        Ok(())
    }

    pub fn verify_pin(&mut self, pin: &str) -> Result<PinVerifyDto, String> {
        let mut token = self
            .read_token()
            .ok_or_else(|| "Background service credentials could not be found.".to_string())?;
        let body = VerifyPinBody {
            pin: pin.to_string(),
        };
        let res = self
            .apply_auth(
                self.agent
                    .post(&format!("{}/internal/pin/verify", self.base_url)),
                &token,
                false,
            )
            .send_json(&body);
        platform::zeroize_string(&mut token);
        drop(body);

        let mut parsed = match res {
            Ok(resp) => {
                let resp = ensure_no_redirect(resp)?;
                read_bounded_json::<PinVerifyDto>(resp, MAX_IPC_BYTES)
                    .map_err(|e| platform::sanitize_user_error(&e))?
            }
            Err(ureq::Error::Status(401, resp)) | Err(ureq::Error::Status(429, resp)) => {
                read_bounded_json::<PinVerifyDto>(resp, MAX_IPC_BYTES)
                    .map_err(|e| platform::sanitize_user_error(&e))?
            }
            Err(err) => return Err(Self::extract_error(err, "Could not verify PIN")),
        };

        // Keep the unlock token strictly inside IpcClient (never leak it to UI state).
        let tok = parsed.unlock_token.take();
        if parsed.ok {
            self.set_unlock_token(tok);
        } else if let Some(mut bad_tok) = tok {
            platform::zeroize_string(&mut bad_tok);
        }
        Ok(parsed)
    }

    pub fn refresh_pairing(&self) -> Result<(), String> {
        let mut token = self
            .read_token()
            .ok_or_else(|| "Background service credentials could not be found.".to_string())?;
        let res = self
            .apply_auth(
                self.agent
                    .post(&format!("{}/internal/pairing/refresh", self.base_url)),
                &token,
                true,
            )
            .call();
        platform::zeroize_string(&mut token);
        let _ = ensure_no_redirect(
            res.map_err(|e| Self::extract_error(e, "Could not refresh QR code"))?,
        )?;
        Ok(())
    }

    pub fn update_settings(
        &self,
        paused: Option<bool>,
        camera_enabled: Option<bool>,
    ) -> Result<(), String> {
        let mut token = self
            .read_token()
            .ok_or_else(|| "Background service credentials could not be found.".to_string())?;
        let body = UpdateSettingsBody {
            paused,
            camera_enabled,
        };
        let res = self
            .apply_auth(
                self.agent
                    .post(&format!("{}/internal/settings", self.base_url)),
                &token,
                true,
            )
            .send_json(&body);
        platform::zeroize_string(&mut token);
        let _ = ensure_no_redirect(
            res.map_err(|e| Self::extract_error(e, "Settings update failed"))?,
        )?;
        Ok(())
    }

    #[allow(dead_code)]
    pub fn unpair_device(&mut self) -> Result<(), String> {
        let mut token = self
            .read_token()
            .ok_or_else(|| "Background service credentials could not be found.".to_string())?;
        let res = self
            .apply_auth(
                self.agent
                    .post(&format!("{}/internal/unpair", self.base_url)),
                &token,
                true,
            )
            .call();
        platform::zeroize_string(&mut token);
        let _ = ensure_no_redirect(
            res.map_err(|e| Self::extract_error(e, "Could not unpair device"))?,
        )?;
        Ok(())
    }

    pub fn lock_ack(&self) -> Result<(), String> {
        let mut token = self
            .read_token()
            .ok_or_else(|| "Background service credentials could not be found.".to_string())?;
        let res = self
            .apply_auth(
                self.agent
                    .post(&format!("{}/internal/lock/ack", self.base_url)),
                &token,
                false,
            )
            .call();
        platform::zeroize_string(&mut token);
        let _ = ensure_no_redirect(
            res.map_err(|e| Self::extract_error(e, "Could not acknowledge screen lock"))?,
        )?;
        Ok(())
    }

    pub fn fetch_pending_capture(&self) -> Result<(Option<PendingCaptureDto>, bool), String> {
        let mut token = self
            .read_token()
            .ok_or_else(|| "Background service credentials could not be found.".to_string())?;
        let res = self
            .apply_auth(
                self.agent
                    .get(&format!("{}/internal/camera/pending", self.base_url)),
                &token,
                false,
            )
            .call();
        platform::zeroize_string(&mut token);
        let resp = ensure_no_redirect(
            res.map_err(|e| Self::extract_error(e, "Could not check pending camera requests"))?,
        )?;
        let parsed = read_bounded_json::<PendingCaptureResponse>(resp, MAX_IPC_BYTES)
            .map_err(|e| platform::sanitize_user_error(&e))?;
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
        let mut token = self
            .read_token()
            .ok_or_else(|| "Background service credentials could not be found.".to_string())?;
        let body = UploadPhotoBody {
            request_id: request_id.to_string(),
            source: source.to_string(),
            note: note.to_string(),
            notice_shown,
            image_base64: base64::engine::general_purpose::STANDARD.encode(jpeg_bytes),
        };
        let res = self
            .apply_auth(
                self.agent
                    .post(&format!("{}/internal/camera/upload", self.base_url)),
                &token,
                false,
            )
            .send_json(&body);
        platform::zeroize_string(&mut token);
        drop(body);
        let _ = ensure_no_redirect(
            res.map_err(|e| Self::extract_error(e, "Photo upload failed"))?,
        )?;
        Ok(())
    }

    pub fn report_camera_failed(&self, request_id: &str, reason: &str) -> Result<(), String> {
        let mut token = self
            .read_token()
            .ok_or_else(|| "Background service credentials could not be found.".to_string())?;
        let body = CameraFailedBody {
            request_id: request_id.to_string(),
            reason: reason.to_string(),
        };
        let res = self
            .apply_auth(
                self.agent
                    .post(&format!("{}/internal/camera/failed", self.base_url)),
                &token,
                false,
            )
            .send_json(&body);
        platform::zeroize_string(&mut token);
        let _ = ensure_no_redirect(
            res.map_err(|e| Self::extract_error(e, "Could not report camera error"))?,
        )?;
        Ok(())
    }
}

fn ensure_no_redirect(resp: ureq::Response) -> Result<ureq::Response, String> {
    if (300..400).contains(&resp.status()) {
        return Err(
            "Unexpected redirect from the background service was blocked for security.".to_string(),
        );
    }
    Ok(resp)
}

fn read_bounded_bytes(resp: ureq::Response, max_bytes: u64) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    resp.into_reader()
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|_| "Could not read response from the background service.".to_string())?;
    if buf.len() as u64 > max_bytes {
        platform::zeroize_bytes(&mut buf);
        return Err("Response exceeded maximum allowed size limit.".to_string());
    }
    Ok(buf)
}

fn read_bounded_string(resp: ureq::Response, max_bytes: u64) -> Result<String, String> {
    let bytes = read_bounded_bytes(resp, max_bytes)?;
    String::from_utf8(bytes)
        .map_err(|_| "Invalid UTF-8 response from the background service.".to_string())
}

fn read_bounded_json<T: DeserializeOwned>(
    resp: ureq::Response,
    max_bytes: u64,
) -> Result<T, String> {
    let mut bytes = read_bounded_bytes(resp, max_bytes)?;
    let parsed = serde_json::from_slice::<T>(&bytes)
        .map_err(|_| "Invalid response from the background service.".to_string());
    platform::zeroize_bytes(&mut bytes);
    parsed
}

/// Resolves `%ProgramData%` via Win32 `SHGetKnownFolderPath(FOLDERID_ProgramData)`.
fn resolve_program_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct Guid {
            data1: u32,
            data2: u16,
            data3: u16,
            data4: [u8; 8],
        }
        #[link(name = "shell32")]
        extern "system" {
            fn SHGetKnownFolderPath(
                rfid: *const Guid,
                dw_flags: u32,
                h_token: isize,
                ppsz_path: *mut *mut u16,
            ) -> i32;
        }
        #[link(name = "ole32")]
        extern "system" {
            fn CoTaskMemFree(pv: *mut std::ffi::c_void);
        }
        // FOLDERID_ProgramData = {62AB5D82-FDC1-4DC3-A9DD-070D1D495D97}
        const FOLDERID_PROGRAM_DATA: Guid = Guid {
            data1: 0x62AB_5D82,
            data2: 0xFDC1,
            data3: 0x4DC3,
            data4: [0xA9, 0xDD, 0x07, 0x0D, 0x1D, 0x49, 0x5D, 0x97],
        };
        let mut raw_ptr: *mut u16 = std::ptr::null_mut();
        unsafe {
            let hr = SHGetKnownFolderPath(&FOLDERID_PROGRAM_DATA, 0, 0, &mut raw_ptr);
            if hr == 0 && !raw_ptr.is_null() {
                let mut len = 0usize;
                while *raw_ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(raw_ptr, len);
                let path = PathBuf::from(String::from_utf16_lossy(slice));
                CoTaskMemFree(raw_ptr as *mut std::ffi::c_void);
                if path.is_absolute() {
                    return Some(path);
                }
            }
        }
        None
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    fn spawn_one_shot_server(response: String) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().expect("local_addr").port();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
            let mut req_bytes = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        req_bytes.extend_from_slice(&chunk[..n]);
                        let text = String::from_utf8_lossy(&req_bytes);
                        if let Some(hdr_end) = text.find("\r\n\r\n") {
                            let content_len = text[..hdr_end]
                                .lines()
                                .find_map(|line| {
                                    let (k, v) = line.split_once(':')?;
                                    if k.trim().eq_ignore_ascii_case("content-length") {
                                        v.trim().parse::<usize>().ok()
                                    } else {
                                        None
                                    }
                                })
                                .unwrap_or(0);
                            if req_bytes.len() >= hdr_end + 4 + content_len {
                                break;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
            String::from_utf8_lossy(&req_bytes).to_string()
        });
        (format!("http://127.0.0.1:{port}"), handle)
    }

    #[test]
    fn redirects_are_blocked_without_following() {
        let resp = "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:9/steal\r\nContent-Length: 0\r\n\r\n".to_string();
        let (base_url, handle) = spawn_one_shot_server(resp);
        let client = IpcClient::with_base_url_and_token(base_url, "secret-helper".to_string());
        let err = client.fetch_state().expect_err("redirect must fail");
        assert!(err.to_ascii_lowercase().contains("redirect"), "got: {err}");
        let req = handle.join().expect("server thread");
        assert!(req.contains("X-Helper-Token: secret-helper"));
    }

    #[test]
    fn oversized_response_is_rejected_by_body_cap() {
        let body = "a".repeat((MAX_IPC_BYTES as usize) + 64);
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        let (base_url, handle) = spawn_one_shot_server(resp);
        let client = IpcClient::with_base_url_and_token(base_url, "tok".to_string());
        let err = client.fetch_state().expect_err("oversize must fail");
        assert!(
            err.to_ascii_lowercase().contains("large response"),
            "got: {err}"
        );
        let _ = handle.join();
    }

    #[test]
    fn unlock_token_saved_sent_and_cleared() {
        let verify_body = r#"{"ok":true,"failed_attempts":0,"locked_until_unix":0,"retry_after_secs":0,"unlock_token":"utok-123"}"#;
        let verify_resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            verify_body.len(),
            verify_body
        );
        let (base_url, handle) = spawn_one_shot_server(verify_resp);
        let mut client = IpcClient::with_base_url_and_token(base_url, "htok-999".to_string());
        let res = client.verify_pin("123456").expect("verify_pin ok");
        assert!(res.ok);
        assert!(res.unlock_token.is_none(), "token must not leak outside IpcClient");
        assert!(client.has_unlock_token());
        let _ = handle.join();

        let state_body = r#"{"laptop_name":"Test","paused":false}"#;
        let state_resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            state_body.len(),
            state_body
        );
        let (base_url2, handle2) = spawn_one_shot_server(state_resp);
        client.base_url = base_url2;
        let _ = client.fetch_state().expect("fetch_state ok");
        let sent_req = handle2.join().expect("server thread");
        assert!(
            sent_req.to_ascii_lowercase().contains("x-unlock-token: utok-123"),
            "missing unlock header in: {sent_req}"
        );

        client.clear_unlock_token();
        assert!(!client.has_unlock_token());
    }
}
