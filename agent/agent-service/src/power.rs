//! Strict allow-listed power control manager with cancellable timed actions.
//!
//! No arbitrary shell commands are ever accepted. Only `lock`, `sleep`, `restart`,
//! and `shutdown` are permitted.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::task::JoinHandle;
use tracing::{info, warn};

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

struct InnerState {
    scheduled: Option<ScheduledPower>,
    task: Option<JoinHandle<()>>,
}

#[derive(Clone)]
pub struct PowerManager {
    inner: Arc<Mutex<InnerState>>,
    pending_helper_lock: Arc<AtomicBool>,
    dry_run: bool,
}

impl PowerManager {
    pub fn new(dry_run: bool) -> Self {
        Self {
            inner: Arc::new(Mutex::new(InnerState {
                scheduled: None,
                task: None,
            })),
            pending_helper_lock: Arc::new(AtomicBool::new(false)),
            dry_run,
        }
    }

    pub fn take_pending_helper_lock(&self) -> bool {
        self.pending_helper_lock.swap(false, Ordering::SeqCst)
    }

    pub fn current_scheduled(&self) -> Option<ScheduledPower> {
        self.inner.lock().expect("power lock poisoned").scheduled.clone()
    }

    pub fn cancel(&self) -> Option<PowerAction> {
        let mut guard = self.inner.lock().expect("power lock poisoned");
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

        let mut guard = self.inner.lock().expect("power lock poisoned");
        if let Some(old) = guard.task.take() {
            old.abort();
        }

        let mgr = self.clone();
        let handle = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(delay_seconds)).await;
            {
                let mut g = mgr.inner.lock().expect("power lock poisoned");
                g.scheduled = None;
                g.task = None;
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
            use std::process::Command;
            match action {
                PowerAction::Lock => {
                    // Signal the signed-in helper in Session 1 to lock the workstation.
                    self.pending_helper_lock.store(true, Ordering::SeqCst);
                    info!("Queued workstation lock for signed-in helper");
                    Ok(())
                }
                PowerAction::Sleep => {
                    // Delay slightly so the HTTP 200 response reaches the phone before suspend.
                    tokio::spawn(async {
                        tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                        if let Err(err) = Command::new("rundll32.exe")
                            .args(["powrprof.dll,SetSuspendState", "0,0,0"])
                            .spawn()
                        {
                            warn!("failed to invoke SetSuspendState: {err}");
                        }
                    });
                    info!("Scheduled immediate sleep");
                    Ok(())
                }
                PowerAction::Restart => {
                    let status = Command::new("shutdown.exe")
                        .args(["/r", "/t", "2"])
                        .status();
                    match status {
                        Ok(s) if s.success() => {
                            info!("Executed power action: restart (/t 2)");
                            Ok(())
                        }
                        Ok(s) => Err(format!("shutdown.exe /r exited with status {s}")),
                        Err(e) => Err(format!("failed to invoke shutdown.exe: {e}")),
                    }
                }
                PowerAction::Shutdown => {
                    let status = Command::new("shutdown.exe")
                        .args(["/s", "/t", "2"])
                        .status();
                    match status {
                        Ok(s) if s.success() => {
                            info!("Executed power action: shutdown (/t 2)");
                            Ok(())
                        }
                        Ok(s) => Err(format!("shutdown.exe /s exited with status {s}")),
                        Err(e) => Err(format!("failed to invoke shutdown.exe: {e}")),
                    }
                }
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            Err(format!("power action {} is only supported on Windows", action.as_str()))
        }
    }
}
