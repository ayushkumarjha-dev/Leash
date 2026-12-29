//! SQLite persistence for single paired phone, 60s one-time pairing tokens,
//! replay nonces, Argon2id PIN hash + serialized lockout, persistent settings, and activity logs.

use anyhow::{Context, Result};
use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use chrono::Utc;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::{Arc, Mutex};
use zeroize::Zeroizing;

pub const PAIRING_TOKEN_TTL_SECS: i64 = 60;
pub const NONCE_RETENTION_SECS: i64 = 300;
pub const PIN_MAX_FREE_ATTEMPTS: u32 = 5;
pub const MAX_ACTIVITY_ROWS: i64 = 2000;

#[derive(Debug, Clone, Serialize)]
pub struct PairedDevice {
    pub device_id: String,
    pub device_name: String,
    pub device_model: String,
    pub public_key_spki_b64: String,
    pub paired_at: i64,
    pub last_seen: i64,
    pub revoked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActivityEntry {
    pub id: i64,
    pub title: String,
    pub detail: String,
    pub timestamp: i64,
    pub is_alert: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentSettings {
    pub paused: bool,
    pub camera_enabled: bool,
    pub mdns_enabled: bool,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            paused: false,
            camera_enabled: true,
            mdns_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PinVerifyResult {
    pub ok: bool,
    pub failed_attempts: u32,
    pub locked_until_unix: i64,
    pub retry_after_secs: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unlock_token: Option<String>,
}

#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
    /// Serializes PIN verification end-to-end (check -> reserve attempt -> Argon2id -> finalize)
    /// to eliminate TOCTOU lockout races (`SEC-20`).
    pin_verify_lock: Arc<Mutex<()>>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create db dir {}", parent.display()))?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("failed to open SQLite db {}", path.display()))?;
        Self::init(conn)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS pairing_tokens (
                token TEXT PRIMARY KEY,
                expires_at INTEGER NOT NULL,
                used INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS devices (
                device_id TEXT PRIMARY KEY,
                device_name TEXT NOT NULL,
                device_model TEXT NOT NULL DEFAULT '',
                public_key_spki_b64 TEXT NOT NULL,
                paired_at INTEGER NOT NULL,
                last_seen INTEGER NOT NULL,
                revoked INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS nonces (
                nonce TEXT PRIMARY KEY,
                seen_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS activity_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                detail TEXT NOT NULL,
                timestamp INTEGER NOT NULL,
                is_alert INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )
        .context("failed to initialize SQLite schema")?;
        // Safe migration for pre-existing DBs created before device_model column existed.
        let _ = conn.execute(
            "ALTER TABLE devices ADD COLUMN device_model TEXT NOT NULL DEFAULT ''",
            [],
        );
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            pin_verify_lock: Arc::new(Mutex::new(())),
        })
    }

    fn lock_conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| anyhow::anyhow!("store database lock poisoned"))
    }

    /// Generates a fresh, cryptographically random one-time pairing token valid for 60 seconds.
    /// Invalidates all previous unused tokens so old QR codes stop working immediately.
    pub fn create_pairing_token(&self) -> Result<(String, i64)> {
        let mut raw = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut raw);
        let token = hex::encode_upper(raw);
        let now = Utc::now().timestamp();
        let expires_at = now + PAIRING_TOKEN_TTL_SECS;

        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM pairing_tokens", [])?;
        conn.execute(
            "INSERT INTO pairing_tokens (token, expires_at, used) VALUES (?1, ?2, 0)",
            params![token, expires_at],
        )?;
        Ok((token, expires_at))
    }

    /// Returns the newest unused, unexpired pairing token if one exists.
    pub fn active_pairing_token(&self) -> Result<Option<(String, i64)>> {
        let now = Utc::now().timestamp();
        let conn = self.lock_conn()?;
        let row = conn
            .query_row(
                "SELECT token, expires_at FROM pairing_tokens
                 WHERE used = 0 AND expires_at >= ?1
                 ORDER BY expires_at DESC LIMIT 1",
                params![now],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()?;
        Ok(row)
    }

    /// Atomically verifies no phone is already paired, consumes the 60s token, and stores the phone
    /// inside a `BEGIN IMMEDIATE ... COMMIT` SQLite transaction (`SEC-41`) so a failed insert
    /// rolls back and never burns a valid one-time token.
    pub fn pair_single_device(
        &self,
        token: &str,
        device_id: &str,
        device_name: &str,
        device_model: &str,
        public_key_spki_b64: &str,
    ) -> Result<std::result::Result<(), &'static str>> {
        let now = Utc::now().timestamp();
        let conn = self.lock_conn()?;
        conn.execute_batch("BEGIN IMMEDIATE")?;

        let result = (|| -> Result<std::result::Result<(), &'static str>> {
            let active_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM devices WHERE revoked = 0",
                [],
                |r| r.get(0),
            )?;
            if active_count > 0 {
                return Ok(Err("ALREADY_PAIRED"));
            }

            let affected = conn.execute(
                "UPDATE pairing_tokens SET used = 1 WHERE token = ?1 AND used = 0 AND expires_at >= ?2",
                params![token, now],
            )?;
            if affected != 1 {
                return Ok(Err("PAIR_TOKEN_INVALID"));
            }

            conn.execute(
                "
                INSERT INTO devices (device_id, device_name, device_model, public_key_spki_b64, paired_at, last_seen, revoked)
                VALUES (?1, ?2, ?3, ?4, ?5, ?5, 0)
                ON CONFLICT(device_id) DO UPDATE SET
                    device_name = excluded.device_name,
                    device_model = excluded.device_model,
                    public_key_spki_b64 = excluded.public_key_spki_b64,
                    last_seen = excluded.last_seen,
                    revoked = 0
                ",
                params![device_id, device_name, device_model, public_key_spki_b64, now],
            )?;
            conn.execute("DELETE FROM pairing_tokens", [])?;
            Ok(Ok(()))
        })();

        match result {
            Ok(Ok(())) => {
                conn.execute_batch("COMMIT")?;
                Ok(Ok(()))
            }
            Ok(Err(code)) => {
                let _ = conn.execute_batch("ROLLBACK");
                Ok(Err(code))
            }
            Err(err) => {
                let _ = conn.execute_batch("ROLLBACK");
                Err(err)
            }
        }
    }

    pub fn has_active_device(&self) -> Result<bool> {
        let conn = self.lock_conn()?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM devices WHERE revoked = 0",
            [],
            |r| r.get(0),
        )?;
        Ok(count > 0)
    }

    pub fn get_device(&self, device_id: &str) -> Result<Option<PairedDevice>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT device_id, device_name, device_model, public_key_spki_b64, paired_at, last_seen, revoked
             FROM devices WHERE device_id = ?1",
        )?;
        let row = stmt
            .query_row(params![device_id], |r| {
                Ok(PairedDevice {
                    device_id: r.get(0)?,
                    device_name: r.get(1)?,
                    device_model: r.get(2)?,
                    public_key_spki_b64: r.get(3)?,
                    paired_at: r.get(4)?,
                    last_seen: r.get(5)?,
                    revoked: r.get::<_, i64>(6)? != 0,
                })
            })
            .optional()?;
        Ok(row)
    }

    pub fn list_devices(&self) -> Result<Vec<PairedDevice>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT device_id, device_name, device_model, public_key_spki_b64, paired_at, last_seen, revoked
             FROM devices WHERE revoked = 0 ORDER BY last_seen DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PairedDevice {
                    device_id: r.get(0)?,
                    device_name: r.get(1)?,
                    device_model: r.get(2)?,
                    public_key_spki_b64: r.get(3)?,
                    paired_at: r.get(4)?,
                    last_seen: r.get(5)?,
                    revoked: r.get::<_, i64>(6)? != 0,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    #[cfg(test)]
    pub fn revoke_device(&self, device_id: &str) -> Result<bool> {
        let conn = self.lock_conn()?;
        let affected = conn.execute(
            "UPDATE devices SET revoked = 1 WHERE device_id = ?1",
            params![device_id],
        )?;
        Ok(affected > 0)
    }

    /// Revokes all active paired devices (used by PIN-authenticated `/internal/unpair`, `SEC-18`).
    pub fn revoke_all_active_devices(&self) -> Result<usize> {
        let conn = self.lock_conn()?;
        let affected = conn.execute("UPDATE devices SET revoked = 1 WHERE revoked = 0", [])?;
        conn.execute("DELETE FROM nonces", [])?;
        conn.execute("DELETE FROM pairing_tokens", [])?;
        Ok(affected)
    }

    pub fn touch_device(&self, device_id: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE devices SET last_seen = ?1 WHERE device_id = ?2",
            params![Utc::now().timestamp(), device_id],
        )?;
        Ok(())
    }

    /// Inserts a nonce if never seen before (returns `true`); returns `false` on replay.
    pub fn record_nonce(&self, nonce: &str) -> Result<bool> {
        let now = Utc::now().timestamp();
        let conn = self.lock_conn()?;
        conn.execute(
            "DELETE FROM nonces WHERE seen_at < ?1",
            params![now - NONCE_RETENTION_SECS],
        )?;
        let affected = conn.execute(
            "INSERT OR IGNORE INTO nonces (nonce, seen_at) VALUES (?1, ?2)",
            params![nonce, now],
        )?;
        Ok(affected == 1)
    }

    pub fn log_activity(&self, title: &str, detail: &str, is_alert: bool) -> Result<()> {
        let safe_title = sanitize_log_text(title, 120);
        let safe_detail = sanitize_log_text(detail, 300);
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO activity_log (title, detail, timestamp, is_alert) VALUES (?1, ?2, ?3, ?4)",
            params![safe_title, safe_detail, Utc::now().timestamp(), is_alert as i64],
        )?;
        // Enforce bounded activity_log quota (`SEC-25`).
        let _ = conn.execute(
            "DELETE FROM activity_log WHERE id NOT IN (SELECT id FROM activity_log ORDER BY id DESC LIMIT ?1)",
            params![MAX_ACTIVITY_ROWS],
        );
        Ok(())
    }

    pub fn prune_activity_log(&self) -> Result<usize> {
        let conn = self.lock_conn()?;
        let deleted = conn.execute(
            "DELETE FROM activity_log WHERE id NOT IN (SELECT id FROM activity_log ORDER BY id DESC LIMIT ?1)",
            params![MAX_ACTIVITY_ROWS],
        )?;
        Ok(deleted)
    }

    pub fn list_recent_activity(&self, limit: usize) -> Result<Vec<ActivityEntry>> {
        let capped = limit.clamp(1, 100) as i64;
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, title, detail, timestamp, is_alert
             FROM activity_log ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![capped], |r| {
                Ok(ActivityEntry {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    detail: r.get(2)?,
                    timestamp: r.get(3)?,
                    is_alert: r.get::<_, i64>(4)? != 0,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn load_settings(&self) -> Result<AgentSettings> {
        let conn = self.lock_conn()?;
        let paused = get_setting_raw(&conn, "paused")?
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let camera_enabled = get_setting_raw(&conn, "camera_enabled")?
            .map(|v| !(v == "0" || v.eq_ignore_ascii_case("false")))
            .unwrap_or(true);
        let mdns_enabled = get_setting_raw(&conn, "mdns_enabled")?
            .map(|v| !(v == "0" || v.eq_ignore_ascii_case("false")))
            .unwrap_or(true);
        Ok(AgentSettings {
            paused,
            camera_enabled,
            mdns_enabled,
        })
    }

    pub fn save_setting(&self, key: &str, value: bool) -> Result<()> {
        self.set_setting_str(key, if value { "1" } else { "0" })
    }

    pub fn get_setting_str(&self, key: &str) -> Result<Option<String>> {
        let conn = self.lock_conn()?;
        get_setting_raw(&conn, key)
    }

    pub fn set_setting_str(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        set_setting_raw(&conn, key, value)
    }

    pub fn terms_accepted(&self) -> bool {
        self.get_setting_str("terms_accepted")
            .ok()
            .flatten()
            .map(|v| v == "1")
            .unwrap_or(false)
    }

    pub fn has_pin_checked(&self) -> Result<bool> {
        Ok(self
            .get_setting_str("pin_hash")?
            .map(|v| !v.is_empty())
            .unwrap_or(false))
    }

    #[cfg(test)]
    pub fn has_pin(&self) -> bool {
        self.has_pin_checked().unwrap_or(false)
    }

    pub fn setup_complete(&self) -> bool {
        self.terms_accepted()
            && self.has_pin_checked().unwrap_or(false)
            && self.has_active_device().unwrap_or(false)
    }

    pub fn pin_lockout_state(&self) -> (u32, i64) {
        let failed = self
            .get_setting_str("pin_failed_attempts")
            .ok()
            .flatten()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0);
        let locked_until = self
            .get_setting_str("pin_locked_until")
            .ok()
            .flatten()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0);
        (failed, locked_until)
    }

    /// Hashes a 6-digit PIN with Argon2id and clears any prior lockout counter.
    pub fn set_pin(&self, pin: &str) -> Result<()> {
        if !is_valid_six_digit_pin(pin) {
            anyhow::bail!("PIN must be exactly 6 ASCII digits");
        }
        let pin_buf = Zeroizing::new(pin.as_bytes().to_vec());
        let salt = SaltString::generate(&mut OsRng);
        let hash = Argon2::default()
            .hash_password(&pin_buf, &salt)
            .map_err(|e| anyhow::anyhow!("Argon2 hash failed: {e}"))?
            .to_string();
        let conn = self.lock_conn()?;
        set_setting_raw(&conn, "pin_hash", &hash)?;
        set_setting_raw(&conn, "pin_failed_attempts", "0")?;
        set_setting_raw(&conn, "pin_locked_until", "0")?;
        Ok(())
    }

    /// Verifies the PIN with Argon2id and enforces increasing delays after 5 wrong tries:
    /// 5th fail -> 30s, 6th -> 60s, 7th -> 120s, 8th -> 300s, 9th+ -> 600s.
    ///
    /// Hardening (`SEC-20`):
    /// - Validates exact 6 ASCII digits BEFORE allocating Argon2id memory.
    /// - Holds `pin_verify_lock` across the entire operation AND reserves the incremented
    ///   attempt counter in SQLite before hashing (clearing it on match), preventing concurrent
    ///   TOCTOU lockout bypasses and crash-refund oracle attacks.
    pub fn verify_pin(&self, pin: &str) -> Result<PinVerifyResult> {
        if !is_valid_six_digit_pin(pin) {
            anyhow::bail!("PIN must be exactly 6 ASCII digits");
        }

        let _serial = self
            .pin_verify_lock
            .lock()
            .map_err(|_| anyhow::anyhow!("PIN verification lock poisoned"))?;

        let now = Utc::now().timestamp();
        let (stored_hash, reserved_failed, reserved_locked_until) = {
            let conn = self.lock_conn()?;
            let h = get_setting_raw(&conn, "pin_hash")?.unwrap_or_default();
            let f = get_setting_raw(&conn, "pin_failed_attempts")?
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0);
            let l = get_setting_raw(&conn, "pin_locked_until")?
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0);

            if h.is_empty() {
                anyhow::bail!("No PIN is configured");
            }
            if l > now {
                return Ok(PinVerifyResult {
                    ok: false,
                    failed_attempts: f,
                    locked_until_unix: l,
                    retry_after_secs: l - now,
                    unlock_token: None,
                });
            }

            // Atomically reserve this attempt before Argon2id hashing.
            let next_failed = f.saturating_add(1);
            let delay = delay_for_failed_attempts(next_failed);
            let next_locked_until = if delay > 0 { now + delay } else { 0 };
            set_setting_raw(&conn, "pin_failed_attempts", &next_failed.to_string())?;
            set_setting_raw(&conn, "pin_locked_until", &next_locked_until.to_string())?;
            (h, next_failed, next_locked_until)
        };

        let pin_buf = Zeroizing::new(pin.as_bytes().to_vec());
        let parsed = PasswordHash::new(&stored_hash)
            .map_err(|e| anyhow::anyhow!("stored PIN hash invalid: {e}"))?;
        let matches = Argon2::default()
            .verify_password(&pin_buf, &parsed)
            .is_ok();

        if matches {
            let conn = self.lock_conn()?;
            set_setting_raw(&conn, "pin_failed_attempts", "0")?;
            set_setting_raw(&conn, "pin_locked_until", "0")?;
            return Ok(PinVerifyResult {
                ok: true,
                failed_attempts: 0,
                locked_until_unix: 0,
                retry_after_secs: 0,
                unlock_token: None,
            });
        }

        let retry_after = if reserved_locked_until > now {
            reserved_locked_until - now
        } else {
            0
        };
        Ok(PinVerifyResult {
            ok: false,
            failed_attempts: reserved_failed,
            locked_until_unix: reserved_locked_until,
            retry_after_secs: retry_after,
            unlock_token: None,
        })
    }

    /// Test helper simulating a closed/corrupt DB connection for fail-closed checks.
    #[cfg(test)]
    pub fn break_db_for_test(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("DROP TABLE devices; DROP TABLE settings;");
        }
    }
}

pub fn is_valid_six_digit_pin(pin: &str) -> bool {
    pin.len() == 6 && pin.bytes().all(|b| b.is_ascii_digit())
}

pub fn sanitize_log_text(input: &str, max_chars: usize) -> String {
    input
        .chars()
        .filter(|c| !c.is_control() || *c == ' ')
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

fn delay_for_failed_attempts(failed: u32) -> i64 {
    if failed < PIN_MAX_FREE_ATTEMPTS {
        0
    } else {
        match failed - PIN_MAX_FREE_ATTEMPTS {
            0 => 30,
            1 => 60,
            2 => 120,
            3 => 300,
            _ => 600,
        }
    }
}

fn get_setting_raw(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| {
            r.get::<_, String>(0)
        })
        .optional()?)
}

fn set_setting_raw(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}
