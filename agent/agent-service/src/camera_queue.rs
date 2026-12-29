//! Coordinates camera capture requests between `agent-service` (Session 0 / HTTPS API)
//! and `agent-helper` (signed-in desktop session holding camera access).
//!
//! Hardening (`SEC-21`, `SEC-25`):
//! - Separate bounded slots for `Manual` vs `WrongPassword` so failed-logon bursts never evict manual jobs.
//! - TTL expiry (60s for `WrongPassword`, 30s for `Manual`) prevents stale captures.
//! - Upload handlers verify an active pending `request_id` exists and match its `source`.

use crate::photos::PhotoSource;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

const MAX_MANUAL_JOBS: usize = 4;
const MAX_AUTO_JOBS: usize = 4;
const MANUAL_JOB_TTL: Duration = Duration::from_secs(30);
const WRONG_PASSWORD_JOB_TTL: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Serialize)]
pub struct PendingCapture {
    pub request_id: String,
    pub source: PhotoSource,
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
pub enum CaptureOutcome {
    Uploaded { photo_id: String, notice_shown: bool },
    Failed { reason: String },
}

struct QueueEntry {
    request: PendingCapture,
    enqueued_at: Instant,
    ttl: Duration,
    responder: Option<oneshot::Sender<CaptureOutcome>>,
}

struct Queues {
    manual: VecDeque<QueueEntry>,
    auto: VecDeque<QueueEntry>,
}

#[derive(Clone)]
pub struct CameraQueue {
    inner: Arc<Mutex<Queues>>,
}

impl CameraQueue {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Queues {
                manual: VecDeque::new(),
                auto: VecDeque::new(),
            })),
        }
    }

    fn lock_queues(&self) -> std::sync::MutexGuard<'_, Queues> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn prune_expired(q: &mut VecDeque<QueueEntry>, now: Instant) {
        q.retain_mut(|entry| {
            let alive = now.duration_since(entry.enqueued_at) < entry.ttl;
            if !alive {
                if let Some(tx) = entry.responder.take() {
                    let _ = tx.send(CaptureOutcome::Failed {
                        reason: "capture request expired".to_string(),
                    });
                }
            }
            alive
        });
    }

    /// Enqueues a capture request and returns its `request_id` plus a completion receiver.
    pub fn enqueue(
        &self,
        source: PhotoSource,
        note: impl Into<String>,
    ) -> (PendingCapture, oneshot::Receiver<CaptureOutcome>) {
        let mut raw = [0u8; 8];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut raw);
        let request_id = format!("cam-{}", hex::encode(raw));
        let request = PendingCapture {
            request_id,
            source,
            note: note.into(),
        };
        let (tx, rx) = oneshot::channel();
        let ttl = match source {
            PhotoSource::Manual => MANUAL_JOB_TTL,
            PhotoSource::WrongPassword => WRONG_PASSWORD_JOB_TTL,
        };
        let mut guard = self.lock_queues();
        let now = Instant::now();
        let (target, cap) = match source {
            PhotoSource::Manual => (&mut guard.manual, MAX_MANUAL_JOBS),
            PhotoSource::WrongPassword => (&mut guard.auto, MAX_AUTO_JOBS),
        };
        Self::prune_expired(target, now);
        target.push_back(QueueEntry {
            request: request.clone(),
            enqueued_at: now,
            ttl,
            responder: Some(tx),
        });
        while target.len() > cap {
            if let Some(mut dropped) = target.pop_front() {
                if let Some(r) = dropped.responder.take() {
                    let _ = r.send(CaptureOutcome::Failed {
                        reason: "capture queue full while helper was offline".to_string(),
                    });
                }
            }
        }
        (request, rx)
    }

    /// Called by `agent-helper` polling `/internal/camera/pending` to view the next valid job.
    /// Manual jobs take priority over automatic wrong-password captures.
    pub fn take_next(&self) -> Option<PendingCapture> {
        let mut guard = self.lock_queues();
        let now = Instant::now();
        Self::prune_expired(&mut guard.manual, now);
        Self::prune_expired(&mut guard.auto, now);
        guard
            .manual
            .front()
            .or_else(|| guard.auto.front())
            .map(|e| e.request.clone())
    }

    /// Returns the expected `PhotoSource` for an active, unexpired `request_id`.
    pub fn pending_source(&self, request_id: &str) -> Option<PhotoSource> {
        let mut guard = self.lock_queues();
        let now = Instant::now();
        Self::prune_expired(&mut guard.manual, now);
        Self::prune_expired(&mut guard.auto, now);
        guard
            .manual
            .iter()
            .chain(guard.auto.iter())
            .find(|e| e.request.request_id == request_id)
            .map(|e| e.request.source)
    }

    /// Completes a pending request with either an uploaded photo ID or a failure message.
    pub fn complete(&self, request_id: &str, outcome: CaptureOutcome) -> bool {
        let mut guard = self.lock_queues();
        let Queues { manual, auto } = &mut *guard;
        for q in [manual, auto] {
            if let Some(pos) = q.iter().position(|e| e.request.request_id == request_id) {
                if let Some(mut entry) = q.remove(pos) {
                    if let Some(tx) = entry.responder.take() {
                        let _ = tx.send(outcome);
                    }
                    return true;
                }
            }
        }
        false
    }

    /// Cancels a timed-out request so the helper does not capture a stale photo later.
    pub fn cancel(&self, request_id: &str) {
        let mut guard = self.lock_queues();
        let Queues { manual, auto } = &mut *guard;
        for q in [manual, auto] {
            if let Some(pos) = q.iter().position(|e| e.request.request_id == request_id) {
                q.remove(pos);
            }
        }
    }

    /// Clears all queued capture requests (e.g., on pause or unpair).
    pub fn clear_all(&self) {
        let mut guard = self.lock_queues();
        let Queues { manual, auto } = &mut *guard;
        for q in [manual, auto] {
            while let Some(mut entry) = q.pop_front() {
                if let Some(tx) = entry.responder.take() {
                    let _ = tx.send(CaptureOutcome::Failed {
                        reason: "capture cancelled (paused or unpaired)".to_string(),
                    });
                }
            }
        }
    }
}
