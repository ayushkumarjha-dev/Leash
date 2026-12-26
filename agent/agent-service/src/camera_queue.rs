//! Coordinates camera capture requests between `agent-service` (Session 0 / HTTPS API)
//! and `agent-helper` (signed-in desktop session holding camera access).

use crate::photos::PhotoSource;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

#[derive(Debug, Clone, Serialize)]
pub struct PendingCapture {
    pub request_id: String,
    pub source: PhotoSource,
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
pub enum CaptureOutcome {
    Uploaded { photo_id: String },
    Failed { reason: String },
}

struct QueueEntry {
    request: PendingCapture,
    responder: Option<oneshot::Sender<CaptureOutcome>>,
}

#[derive(Clone)]
pub struct CameraQueue {
    inner: Arc<Mutex<VecDeque<QueueEntry>>>,
}

impl CameraQueue {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(VecDeque::new())),
        }
    }

    /// Enqueues a capture request and returns its `request_id` plus an optional completion receiver.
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
        let mut guard = self.inner.lock().expect("camera queue lock poisoned");
        guard.push_back(QueueEntry {
            request: request.clone(),
            responder: Some(tx),
        });
        // Keep queue bounded if helper is offline for a long period.
        while guard.len() > 8 {
            if let Some(mut dropped) = guard.pop_front() {
                if let Some(r) = dropped.responder.take() {
                    let _ = r.send(CaptureOutcome::Failed {
                        reason: "capture queue overflowed while helper was offline".to_string(),
                    });
                }
            }
        }
        (request, rx)
    }

    /// Called by `agent-helper` polling `/internal/camera/pending` to claim the next job.
    pub fn take_next(&self) -> Option<PendingCapture> {
        let guard = self.inner.lock().expect("camera queue lock poisoned");
        guard.front().map(|e| e.request.clone())
    }

    /// Completes a pending request with either an uploaded photo ID or a failure message.
    pub fn complete(&self, request_id: &str, outcome: CaptureOutcome) -> bool {
        let mut guard = self.inner.lock().expect("camera queue lock poisoned");
        if let Some(pos) = guard.iter().position(|e| e.request.request_id == request_id) {
            if let Some(mut entry) = guard.remove(pos) {
                if let Some(tx) = entry.responder.take() {
                    let _ = tx.send(outcome);
                }
                return true;
            }
        }
        false
    }

    /// Cancels a timed-out request so the helper does not capture a stale photo later.
    pub fn cancel(&self, request_id: &str) {
        let mut guard = self.inner.lock().expect("camera queue lock poisoned");
        if let Some(pos) = guard.iter().position(|e| e.request.request_id == request_id) {
            guard.remove(pos);
        }
    }
}
