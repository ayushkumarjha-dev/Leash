//! Windows Security Event ID 4625 (failed logon) watcher.
//!
//! Hardening (`SEC-10`, `SEC-21`, `SEC-50`):
//! - Resolves `wevtutil.exe` strictly from `%SystemRoot%\System32` via `GetSystemDirectoryW`.
//! - Filters Event 4625 XML for interactive `LogonType` values (`2`, `7`, `11`), rejecting
//!   remote SMB/network/RDP probes (`3`, `10`, etc.).
//! - Applies a monotonic 30-second cooldown BEFORE logging or enqueueing captures.
//! - Retries transient `wevtutil` errors with exponential backoff instead of exiting permanently.

use crate::camera_queue::CameraQueue;
use crate::photos::{PhotoSource, WRONG_PASSWORD_COOLDOWN_SECS};
use crate::store::Store;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::{info, warn};

/// Extracts `<EventRecordID>12345</EventRecordID>` from wevtutil XML output.
pub fn parse_event_record_id(xml: &str) -> Option<u64> {
    let start_tag = "<EventRecordID>";
    let end_tag = "</EventRecordID>";
    let start = xml.find(start_tag)? + start_tag.len();
    let rest = &xml[start..];
    let end = rest.find(end_tag)?;
    rest[..end].trim().parse::<u64>().ok()
}

/// Extracts `<Data Name='LogonType'>2</Data>` (or double-quoted `Name="LogonType"`) from Event XML.
pub fn parse_logon_type(xml: &str) -> Option<u32> {
    for marker in ["Name='LogonType'>", "Name=\"LogonType\">"] {
        if let Some(pos) = xml.find(marker) {
            let rest = &xml[pos + marker.len()..];
            if let Some(end) = rest.find("</Data>") {
                return rest[..end].trim().parse::<u32>().ok();
            }
        }
    }
    None
}

/// Returns true only for local interactive failed logon types:
/// - `2`: Interactive console logon
/// - `7`: Unlock workstation
/// - `11`: CachedInteractive logon
pub fn is_interactive_logon_type(logon_type: Option<u32>) -> bool {
    matches!(logon_type, Some(2 | 7 | 11))
}

pub fn spawn_failed_logon_watcher(
    store: Store,
    camera_queue: CameraQueue,
    camera_enabled: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
) {
    #[cfg(target_os = "windows")]
    {
        tokio::spawn(async move {
            let mut last_record_id: Option<u64> = None;
            let mut initialized = false;
            let mut last_alert_at: Option<Instant> = None;
            let mut error_backoff_secs: u64 = 5;

            loop {
                tokio::time::sleep(Duration::from_secs(if error_backoff_secs > 5 {
                    error_backoff_secs
                } else {
                    5
                }))
                .await;

                let xml = match tokio::task::spawn_blocking(query_latest_4625_xml).await {
                    Ok(Ok(Some(text))) => {
                        error_backoff_secs = 5;
                        text
                    }
                    Ok(Ok(None)) => {
                        error_backoff_secs = 5;
                        initialized = true;
                        continue;
                    }
                    Ok(Err(err)) => {
                        warn!(
                            retry_in_secs = error_backoff_secs,
                            "Event ID 4625 watcher transient/access error (will retry): {err}"
                        );
                        error_backoff_secs = (error_backoff_secs.saturating_mul(2)).min(60);
                        continue;
                    }
                    Err(join_err) => {
                        warn!("Event ID 4625 watcher task error: {join_err}");
                        error_backoff_secs = (error_backoff_secs.saturating_mul(2)).min(60);
                        continue;
                    }
                };

                let Some(record_id) = parse_event_record_id(&xml) else {
                    continue;
                };

                if !initialized {
                    // Baseline to existing latest event so startup doesn't trigger an old photo.
                    last_record_id = Some(record_id);
                    initialized = true;
                    info!("Event ID 4625 watcher active (baseline record {record_id})");
                    continue;
                }

                if last_record_id == Some(record_id) {
                    continue;
                }
                last_record_id = Some(record_id);

                // Ignore non-interactive network/SMB/RDP probes (LogonType 3, 10, etc.).
                let logon_type = parse_logon_type(&xml);
                if !is_interactive_logon_type(logon_type) {
                    continue;
                }

                // Enforce monotonic 30-second cooldown BEFORE logging or enqueueing (`SEC-21`).
                let now = Instant::now();
                if let Some(prev) = last_alert_at {
                    if now.duration_since(prev) < Duration::from_secs(WRONG_PASSWORD_COOLDOWN_SECS)
                    {
                        continue;
                    }
                }
                last_alert_at = Some(now);

                let _ = store.log_activity(
                    "Wrong password detected",
                    &format!(
                        "Security Event ID 4625 (LogonType {}, record #{record_id})",
                        logon_type.unwrap_or(0)
                    ),
                    true,
                );

                if !paused.load(Ordering::Relaxed) && camera_enabled.load(Ordering::Relaxed) {
                    let (_req, _rx) = camera_queue.enqueue(
                        PhotoSource::WrongPassword,
                        format!("Event ID 4625 · record #{record_id}"),
                    );
                }
            }
        });
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (store, camera_queue, camera_enabled, paused);
    }
}

#[cfg(target_os = "windows")]
fn query_latest_4625_xml() -> Result<Option<String>, String> {
    let wevtutil = crate::win_security::system32_exe("wevtutil.exe")
        .map_err(|e| format!("failed to resolve System32 wevtutil.exe: {e}"))?;
    let out = std::process::Command::new(wevtutil)
        .args([
            "qe",
            "Security",
            "/q:*[System[(EventID=4625)] and EventData[(Data[@Name='LogonType']='2' or Data[@Name='LogonType']='7' or Data[@Name='LogonType']='11')]]",
            "/c:1",
            "/rd:true",
            "/f:xml",
        ])
        .output()
        .map_err(|e| format!("failed to run wevtutil: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("wevtutil exited with {}", out.status)
        } else {
            stderr
        });
    }

    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if stdout.is_empty() {
        Ok(None)
    } else {
        Ok(Some(stdout))
    }
}
