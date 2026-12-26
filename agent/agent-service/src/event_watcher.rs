//! Windows Security Event ID 4625 (failed logon) watcher.
//!
//! Reading the Security event log requires Administrator privileges and
//! "Audit Logon" failure auditing to be enabled. When unavailable, the watcher
//! logs a single clear warning and exits cleanly without crashing the service.

use crate::camera_queue::CameraQueue;
use crate::photos::PhotoSource;
use crate::store::Store;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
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
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(5));

            loop {
                interval.tick().await;

                let xml = match query_latest_4625_xml() {
                    Ok(Some(text)) => text,
                    Ok(None) => {
                        initialized = true;
                        continue;
                    }
                    Err(err) => {
                        warn!(
                            "Event ID 4625 watcher disabled (needs Admin + Audit Logon enabled): {err}"
                        );
                        return;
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

                let _ = store.log_activity(
                    "Wrong password detected",
                    &format!("Security Event ID 4625 (record #{record_id})"),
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
    let out = std::process::Command::new("wevtutil")
        .args([
            "qe",
            "Security",
            "/q:*[System[(EventID=4625)]]",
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
