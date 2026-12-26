//! SQLite persistence for paired phones, one-time pairing tokens, replay nonces,
//! persistent agent settings, and activity logs.

use anyhow::{Context, Result};
use chrono::Utc;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub const PAIRING_TOKEN_TTL_SECS: i64 = 900;
pub const NONCE_RETENTION_SECS: i64 = 300;

#[derive(Debug, Clone, Serialize)]
pub struct PairedDevice {
    pub device_id: String,
    pub device_name: String,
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
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            paused: false,
            camera_enabled: true,
        }
    }
}

#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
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
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Generates a fresh, cryptographically random one-time pairing token valid for 120 seconds.
    pub fn create_pairing_token(&self) -> Result<(String, i64)> {
        let mut raw = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut raw);
        let token = hex::encode_upper(raw);
        let now = Utc::now().timestamp();
        let expires_at = now + PAIRING_TOKEN_TTL_SECS;

        let conn = self.conn.lock().expect("store lock poisoned");
        conn.execute(
            "DELETE FROM pairing_tokens WHERE expires_at < ?1 OR used = 1",
            params![now],
        )?;
        conn.execute(
            "INSERT INTO pairing_tokens (token, expires_at, used) VALUES (?1, ?2, 0)",
            params![token, expires_at],
        )?;
        Ok((token, expires_at))
    }

    /// Returns the newest unused, unexpired pairing token if one exists.
    pub fn active_pairing_token(&self) -> Result<Option<(String, i64)>> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().expect("store lock poisoned");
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

    /// Atomically consumes a pairing token if it exists, is unused, and has not expired.
    pub fn consume_pairing_token(&self, token: &str) -> Result<bool> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().expect("store lock poisoned");
        let affected = conn.execute(
            "UPDATE pairing_tokens SET used = 1 WHERE token = ?1 AND used = 0 AND expires_at >= ?2",
            params![token, now],
        )?;
        Ok(affected == 1)
    }

    pub fn upsert_device(
        &self,
        device_id: &str,
        device_name: &str,
        public_key_spki_b64: &str,
    ) -> Result<()> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().expect("store lock poisoned");
        conn.execute(
            "
            INSERT INTO devices (device_id, device_name, public_key_spki_b64, paired_at, last_seen, revoked)
            VALUES (?1, ?2, ?3, ?4, ?4, 0)
            ON CONFLICT(device_id) DO UPDATE SET
                device_name = excluded.device_name,
                public_key_spki_b64 = excluded.public_key_spki_b64,
                last_seen = excluded.last_seen,
                revoked = 0
            ",
            params![device_id, device_name, public_key_spki_b64, now],
        )?;
        Ok(())
    }

    pub fn get_device(&self, device_id: &str) -> Result<Option<PairedDevice>> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT device_id, device_name, public_key_spki_b64, paired_at, last_seen, revoked
             FROM devices WHERE device_id = ?1",
        )?;
        let row = stmt
            .query_row(params![device_id], |r| {
                Ok(PairedDevice {
                    device_id: r.get(0)?,
                    device_name: r.get(1)?,
                    public_key_spki_b64: r.get(2)?,
                    paired_at: r.get(3)?,
                    last_seen: r.get(4)?,
                    revoked: r.get::<_, i64>(5)? != 0,
                })
            })
            .optional()?;
        Ok(row)
    }

    pub fn list_devices(&self) -> Result<Vec<PairedDevice>> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT device_id, device_name, public_key_spki_b64, paired_at, last_seen, revoked
             FROM devices WHERE revoked = 0 ORDER BY last_seen DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PairedDevice {
                    device_id: r.get(0)?,
                    device_name: r.get(1)?,
                    public_key_spki_b64: r.get(2)?,
                    paired_at: r.get(3)?,
                    last_seen: r.get(4)?,
                    revoked: r.get::<_, i64>(5)? != 0,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn revoke_device(&self, device_id: &str) -> Result<bool> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let affected = conn.execute(
            "UPDATE devices SET revoked = 1 WHERE device_id = ?1",
            params![device_id],
        )?;
        Ok(affected > 0)
    }

    pub fn touch_device(&self, device_id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("store lock poisoned");
        conn.execute(
            "UPDATE devices SET last_seen = ?1 WHERE device_id = ?2",
            params![Utc::now().timestamp(), device_id],
        )?;
        Ok(())
    }

    /// Inserts a nonce if never seen before (returns `true`); returns `false` on replay.
    pub fn record_nonce(&self, nonce: &str) -> Result<bool> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().expect("store lock poisoned");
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
        let conn = self.conn.lock().expect("store lock poisoned");
        conn.execute(
            "INSERT INTO activity_log (title, detail, timestamp, is_alert) VALUES (?1, ?2, ?3, ?4)",
            params![title, detail, Utc::now().timestamp(), is_alert as i64],
        )?;
        Ok(())
    }

    pub fn list_recent_activity(&self, limit: usize) -> Result<Vec<ActivityEntry>> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, title, detail, timestamp, is_alert
             FROM activity_log ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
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
        let conn = self.conn.lock().expect("store lock poisoned");
        let paused = conn
            .query_row("SELECT value FROM settings WHERE key = 'paused'", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let camera_enabled = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'camera_enabled'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .map(|v| !(v == "0" || v.eq_ignore_ascii_case("false")))
            .unwrap_or(true);
        Ok(AgentSettings {
            paused,
            camera_enabled,
        })
    }

    pub fn save_setting(&self, key: &str, value: bool) -> Result<()> {
        let conn = self.conn.lock().expect("store lock poisoned");
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, if value { "1" } else { "0" }],
        )?;
        Ok(())
    }
}
