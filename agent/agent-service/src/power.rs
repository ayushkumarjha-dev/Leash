//! Strict allow-listed power control manager with cancellable timed actions.
//!
//! Hardening (`SEC-10`, `SEC-24`, `SEC-42`, `SEC-50`):
//! - Resolves `shutdown.exe` and `rundll32.exe` strictly from `%SystemRoot%\System32`.
//! - Runs blocking `shutdown.exe` inside `tokio::task::spawn_blocking`.
//! - Tracks `task_id` on timed actions to eliminate post-sleep cancel/reschedule races.
//! - Expires stale `pending_helper_lock` requests after 30s and records lock acknowledgements.
//! - Checks paused flag before firing scheduled actions and clears pending lock on pause.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;
use tracing::{info, warn};

const LOCK_REQUEST_TTL: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PowerAction {
    Lock,
    Sleep,
    Restart,
    Shutdown,
}

impl PowerAction {
    pub fn as_str(self) -> &'static str {
        match self {
            PowerAction::Lock => "lock",
            PowerAction::Sleep => "sleep",
            PowerAction::Restart => "restart",
            PowerAction::Shutdown => "shutdown",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ScheduledPower {
    pub action: PowerAction,
    pub execute_at_unix: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LockAckStatus {
    pub ack_at_unix: i64,
    pub locked: bool,
    pub error: Option<String>,
}

struct InnerState {
    scheduled: Option<ScheduledPower>,
    task_id: u64,
    task: Option<JoinHandle<()>>,
    pending_helper_lock_at: Option<Instant>,
    last_lock_ack: Option<LockAckStatus>,
}

#[derive(Clone)]
pub struct PowerManager {
    inner: Arc<Mutex<InnerState>>,
    next_task_id: Arc<AtomicU64>,
    paused: Arc<AtomicBool>,
    dry_run: bool,
}

impl PowerManager {
    #[cfg(test)]
    pub fn new(dry_run: bool) -> Self {
        Self::with_paused(dry_run, Arc::new(AtomicBool::new(false)))
    }

    pub fn with_paused(dry_run: bool, paused: Arc<AtomicBool>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(InnerState {
                scheduled: None,
                task_id: 0,
                task: None,
                pending_helper_lock_at: None,
                last_lock_ack: None,
            })),
            next_task_id: Arc::new(AtomicU64::new(1)),
            paused,
            dry_run,
        }
    }

    fn lock_inner(&self) -> std::sync::MutexGuard<'_, InnerState> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Consumes a pending helper lock request if one exists and is not stale (`<= 30s`).
    pub fn take_pending_helper_lock(&self) -> bool {
        let mut guard = self.lock_inner();
        let Some(queued_at) = guard.pending_helper_lock_at.take() else {
            return false;
        };
        if queued_at.elapsed() <= LOCK_REQUEST_TTL {
            true
        } else {
            warn!("Expired stale pending workstation lock request (> 30s)");
            false
        }
    }

    /// Clears any pending helper lock (e.g., on pause or unpair).
    pub fn clear_pending_helper_lock(&self) {
        let mut guard = self.lock_inner();
        guard.pending_helper_lock_at = None;
    }

    /// Records the helper's lock-screen acknowledgement (`SEC-42`).
    pub fn record_lock_ack(&self, locked: bool, error: Option<String>) {
        let mut guard = self.lock_inner();
        guard.last_lock_ack = Some(LockAckStatus {
            ack_at_unix: chrono::Utc::now().timestamp(),
            locked,
            error,
        });
    }

    #[cfg(test)]
    pub fn last_lock_ack(&self) -> Option<LockAckStatus> {
        self.lock_inner().last_lock_ack.clone()
    }

    pub fn current_scheduled(&self) -> Option<ScheduledPower> {
        self.lock_inner().scheduled.clone()
    }

    pub fn cancel(&self) -> Option<PowerAction> {
        let mut guard = self.lock_inner();
        guard.task_id = guard.task_id.wrapping_add(1);
        if let Some(handle) = guard.task.take() {
            handle.abort();
        }
        guard.scheduled.take().map(|s| s.action)
    }

    /// Executes immediately when `delay_seconds == 0`, or schedules a cancellable timer.
    pub fn trigger(&self, action: PowerAction, delay_seconds: u64) -> Result<Option<ScheduledPower>, String> {
        if delay_seconds > 86_400 {
            return Err("delay_seconds must be between 0 and 86400".to_string());
        }

        if delay_seconds == 0 {
            // Cancel any pending timer if running an immediate action.
            let _ = self.cancel();
            self.execute_now(action)?;
            return Ok(None);
        }

        // Only restart and shutdown support timed scheduling.
        if !matches!(action, PowerAction::Restart | PowerAction::Shutdown) {
            return Err("timed delay is only supported for restart and shutdown".to_string());
        }

        let execute_at_unix = chrono::Utc::now().timestamp() + delay_seconds as i64;
        let scheduled = ScheduledPower {
            action,
            execute_at_unix,
        };

        let my_task_id = self.next_task_id.fetch_add(1, Ordering::SeqCst);
        let mut guard = self.lock_inner();
        if let Some(old) = guard.task.take() {
            old.abort();
        }
        guard.task_id = my_task_id;

        let mgr = self.clone();
        let handle = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(delay_seconds)).await;
            {
                let mut g = mgr.lock_inner();
                // Race guard: only fire if this exact task is still the active scheduled job (`SEC-42`).
                if g.task_id != my_task_id {
                    return;
                }
                g.scheduled = None;
                g.task = None;
            }
            if mgr.paused.load(Ordering::Relaxed) {
                info!("Skipped scheduled power action {:?} because remote access is paused", action);
                return;
            }
            if let Err(err) = mgr.execute_now(action) {
                warn!("scheduled power action {:?} failed: {err}", action);
            }
        });

        guard.scheduled = Some(scheduled.clone());
        guard.task = Some(handle);
        Ok(Some(scheduled))
    }

    fn execute_now(&self, action: PowerAction) -> Result<(), String> {
        if self.dry_run {
            info!("[DRY RUN] Executing power action: {}", action.as_str());
            return Ok(());
        }

        #[cfg(target_os = "windows")]
        {
            match action {
                PowerAction::Lock => {
                    let mut guard = self.lock_inner();
                    guard.pending_helper_lock_at = Some(Instant::now());
                    info!("Queued workstation lock for signed-in helper");
                    Ok(())
                }
                PowerAction::Sleep => {
                    let rundll = crate::win_security::system32_exe("rundll32.exe")
                        .map_err(|e| format!("failed to resolve System32 rundll32.exe: {e}"))?;
                    // Delay slightly so the HTTP 200 response reaches the phone before suspend.
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_millis(350)).await;
                        let _ = tokio::task::spawn_blocking(move || {
                            if let Err(err) = std::process::Command::new(rundll)
                                .args(["powrprof.dll,SetSuspendState", "0,0,0"])
                                .spawn()
                            {
                                warn!("failed to invoke SetSuspendState: {err}");
                            }
                        })
                        .await;
                    });
                    info!("Scheduled immediate sleep");
                    Ok(())
                }
                PowerAction::Restart => {
                    let shutdown = crate::win_security::system32_exe("shutdown.exe")
                        .map_err(|e| format!("failed to resolve System32 shutdown.exe: {e}"))?;
                    tokio::spawn(async move {
                        match tokio::task::spawn_blocking(move || {
                            std::process::Command::new(shutdown)
                                .args(["/r", "/t", "2"])
                                .status()
                        })
                        .await
                        {
                            Ok(Ok(s)) if s.success() => {
                                info!("Executed power action: restart (/t 2)");
                            }
                            Ok(Ok(s)) => {
                                warn!("shutdown.exe /r exited with status {s}");
                            }
                            Ok(Err(e)) => warn!("failed to invoke shutdown.exe: {e}"),
                            Err(e) => warn!("shutdown.exe task join error: {e}"),
                        }
                    });
                    Ok(())
                }
                PowerAction::Shutdown => {
                    let shutdown = crate::win_security::system32_exe("shutdown.exe")
                        .map_err(|e| format!("failed to resolve System32 shutdown.exe: {e}"))?;
                    tokio::spawn(async move {
                        match tokio::task::spawn_blocking(move || {
                            std::process::Command::new(shutdown)
                                .args(["/s", "/t", "2"])
                                .status()
                        })
                        .await
                        {
                            Ok(Ok(s)) if s.success() => {
                                info!("Executed power action: shutdown (/t 2)");
                            }
                            Ok(Ok(s)) => {
                                warn!("shutdown.exe /s exited with status {s}");
                            }
                            Ok(Err(e)) => warn!("failed to invoke shutdown.exe: {e}"),
                            Err(e) => warn!("shutdown.exe task join error: {e}"),
                        }
                    });
                    Ok(())
                }
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            Err(format!("power action {} is only supported on Windows", action.as_str()))
        }
    }
}
