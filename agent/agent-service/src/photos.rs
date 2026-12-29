//! Encrypted photo storage (AES-256-GCM at rest with photo-ID AAD binding `LCP2`),
//! DPAPI-protected `photo.key` (fail-closed on corruption), retention + disk quotas,
//! and monotonic wrong-password Event ID 4625 cooldown tracking.

use crate::win_security;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{Context, Result};
use chrono::Utc;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

pub const DEFAULT_RETENTION_DAYS: i64 = 14;
pub const WRONG_PASSWORD_COOLDOWN_SECS: u64 = 30;
pub const MAX_STORED_PHOTOS: usize = 200;
pub const MAX_TOTAL_STORAGE_BYTES: u64 = 250 * 1024 * 1024;
const PHOTO_BLOB_V2_MAGIC: &[u8] = b"LCP2";
const PHOTO_KEY_ENTROPY: &[u8] = b"Leash-Photo-Key-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhotoSource {
    Manual,
    WrongPassword,
}

impl PhotoSource {
    pub fn as_str(self) -> &'static str {
        match self {
            PhotoSource::Manual => "manual",
            PhotoSource::WrongPassword => "wrong_password",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "wrong_password" => PhotoSource::WrongPassword,
            _ => PhotoSource::Manual,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PhotoMeta {
    pub id: String,
    pub source: PhotoSource,
    pub created_at_unix: i64,
    pub size_bytes: usize,
    pub note: String,
    pub notice_shown: bool,
}

/// Validates JPEG magic bytes (`FF D8 FF`).
pub fn is_valid_jpeg(bytes: &[u8]) -> bool {
    bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF
}

/// Validates photo IDs (`^[A-Za-z0-9_-]{1,64}$`).
pub fn is_valid_photo_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

struct Inner {
    conn: Connection,
    last_wrong_password_capture: Option<Instant>,
}

#[derive(Clone)]
pub struct PhotoStore {
    photos_dir: PathBuf,
    cipher: Arc<Aes256Gcm>,
    inner: Arc<Mutex<Inner>>,
}

impl PhotoStore {
    pub fn open(data_dir: &Path, db_path: &Path) -> Result<Self> {
        let photos_dir = data_dir.join("photos");
        fs::create_dir_all(&photos_dir)
            .with_context(|| format!("failed to create photos dir {}", photos_dir.display()))?;

        let key = load_or_create_key(&data_dir.join("photo.key"))?;
        let cipher = Aes256Gcm::new_from_slice(&key[..]).expect("valid 32-byte AES-256 key");

        let conn = Connection::open(db_path)
            .with_context(|| format!("failed to open photo db {}", db_path.display()))?;
        Self::init(photos_dir, cipher, conn)
    }

    #[cfg(test)]
    pub fn open_temp(dir: &Path) -> Result<Self> {
        Self::open(dir, &dir.join("photos_test.db"))
    }

    fn init(photos_dir: PathBuf, cipher: Aes256Gcm, conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS photos (
                id TEXT PRIMARY KEY,
                source TEXT NOT NULL,
                created_at_unix INTEGER NOT NULL,
                size_bytes INTEGER NOT NULL,
                note TEXT NOT NULL,
                notice_shown INTEGER NOT NULL DEFAULT 1,
                file_name TEXT NOT NULL
            );
            ",
        )
        .context("failed to initialize photos table")?;
        Ok(Self {
            photos_dir,
            cipher: Arc::new(cipher),
            inner: Arc::new(Mutex::new(Inner {
                conn,
                last_wrong_password_capture: None,
            })),
        })
    }

    fn lock_inner(&self) -> Result<std::sync::MutexGuard<'_, Inner>> {
        self.inner
            .lock()
            .map_err(|_| anyhow::anyhow!("photo store lock poisoned"))
    }

    /// Encrypts `jpeg_bytes` with AES-256-GCM (`LCP2 || nonce(12) || ct`, AAD = `id`),
    /// syncs the file before inserting into SQLite, and removes any orphan `.bin` if DB fails.
    pub fn save_photo(
        &self,
        source: PhotoSource,
        jpeg_bytes: &[u8],
        note: &str,
        notice_shown: bool,
    ) -> Result<Option<PhotoMeta>> {
        if !is_valid_jpeg(jpeg_bytes) {
            anyhow::bail!("photo payload is not a valid JPEG (missing FF D8 FF header)");
        }
        let safe_note: String = note
            .chars()
            .filter(|c| !c.is_control() || *c == ' ')
            .take(200)
            .collect::<String>()
            .trim()
            .to_string();

        let now = Utc::now().timestamp();
        let now_mono = Instant::now();
        let mut guard = self.lock_inner()?;

        if source == PhotoSource::WrongPassword {
            if let Some(prev) = guard.last_wrong_password_capture {
                if now_mono.duration_since(prev) < Duration::from_secs(WRONG_PASSWORD_COOLDOWN_SECS)
                {
                    return Ok(None);
                }
            }
            guard.last_wrong_password_capture = Some(now_mono);
        }

        let mut id_bytes = [0u8; 8];
        rand::thread_rng().fill_bytes(&mut id_bytes);
        let id = format!("ph-{}", hex::encode(id_bytes));
        let file_name = format!("{id}.bin");

        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = self
            .cipher
            .encrypt(
                nonce,
                Payload {
                    msg: jpeg_bytes,
                    aad: id.as_bytes(),
                },
            )
            .map_err(|_| anyhow::anyhow!("AES-256-GCM encryption failed"))?;

        let mut blob = Vec::with_capacity(PHOTO_BLOB_V2_MAGIC.len() + 12 + ciphertext.len());
        blob.extend_from_slice(PHOTO_BLOB_V2_MAGIC);
        blob.extend_from_slice(&nonce_bytes);
        blob.extend_from_slice(&ciphertext);

        let full_path = self.safe_photo_path(&file_name)?;
        {
            let mut f = fs::File::create(&full_path)
                .with_context(|| format!("failed to create encrypted photo {}", full_path.display()))?;
            f.write_all(&blob)?;
            f.sync_all()?;
        }

        if let Err(err) = guard.conn.execute(
            "INSERT INTO photos (id, source, created_at_unix, size_bytes, note, notice_shown, file_name)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                source.as_str(),
                now,
                jpeg_bytes.len() as i64,
                safe_note,
                notice_shown as i64,
                file_name,
            ],
        ) {
            // Remove orphan encrypted file on DB insert failure (`SEC-25`).
            let _ = fs::remove_file(&full_path);
            return Err(err.into());
        }

        Ok(Some(PhotoMeta {
            id,
            source,
            created_at_unix: now,
            size_bytes: jpeg_bytes.len(),
            note: safe_note,
            notice_shown,
        }))
    }

    pub fn list_photos(&self) -> Result<Vec<PhotoMeta>> {
        let guard = self.lock_inner()?;
        let mut stmt = guard.conn.prepare(
            "SELECT id, source, created_at_unix, size_bytes, note, notice_shown
             FROM photos ORDER BY created_at_unix DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PhotoMeta {
                    id: r.get(0)?,
                    source: PhotoSource::from_db(&r.get::<_, String>(1)?),
                    created_at_unix: r.get(2)?,
                    size_bytes: r.get::<_, i64>(3)? as usize,
                    note: r.get(4)?,
                    notice_shown: r.get::<_, i64>(5)? != 0,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn read_photo_bytes(&self, id: &str) -> Result<Option<Vec<u8>>> {
        if !is_valid_photo_id(id) {
            return Ok(None);
        }
        let file_name: Option<String> = {
            let guard = self.lock_inner()?;
            guard
                .conn
                .query_row(
                    "SELECT file_name FROM photos WHERE id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .optional()?
        };

        let Some(file_name) = file_name else {
            return Ok(None);
        };
        let blob = fs::read(self.safe_photo_path(&file_name)?)?;
        if let Some(rest) = blob.strip_prefix(PHOTO_BLOB_V2_MAGIC) {
            if rest.len() < 12 + 16 {
                anyhow::bail!("encrypted photo blob truncated");
            }
            let nonce = Nonce::from_slice(&rest[..12]);
            let plaintext = self
                .cipher
                .decrypt(
                    nonce,
                    Payload {
                        msg: &rest[12..],
                        aad: id.as_bytes(),
                    },
                )
                .map_err(|_| anyhow::anyhow!("AES-256-GCM decryption/AAD failed"))?;
            return Ok(Some(plaintext));
        }

        // Legacy v1 compatibility fallback (nonce[12] || ct without AAD).
        if blob.len() < 12 + 16 {
            anyhow::bail!("encrypted photo blob truncated");
        }
        let nonce = Nonce::from_slice(&blob[..12]);
        let plaintext = self
            .cipher
            .decrypt(nonce, &blob[12..])
            .map_err(|_| anyhow::anyhow!("AES-256-GCM decryption failed"))?;
        Ok(Some(plaintext))
    }

    pub fn delete_photo(&self, id: &str) -> Result<bool> {
        if !is_valid_photo_id(id) {
            return Ok(false);
        }
        let file_name: Option<String> = {
            let guard = self.lock_inner()?;
            let found = guard
                .conn
                .query_row(
                    "SELECT file_name FROM photos WHERE id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .optional()?;
            if found.is_some() {
                guard
                    .conn
                    .execute("DELETE FROM photos WHERE id = ?1", params![id])?;
            }
            found
        };

        if let Some(name) = file_name {
            let path = self.safe_photo_path(&name)?;
            remove_file_checked(&path)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Deletes photos older than `retention_days` AND enforces count/disk quotas (`SEC-25`).
    pub fn prune_older_than_days(&self, retention_days: i64) -> Result<usize> {
        let cutoff = Utc::now().timestamp() - retention_days.max(1) * 86_400;
        let mut to_remove: Vec<String> = Vec::new();
        {
            let guard = self.lock_inner()?;
            let mut stmt = guard
                .conn
                .prepare("SELECT file_name FROM photos WHERE created_at_unix < ?1")?;
            let expired = stmt
                .query_map(params![cutoff], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            guard
                .conn
                .execute("DELETE FROM photos WHERE created_at_unix < ?1", params![cutoff])?;
            to_remove.extend(expired);

            // Enforce max count and max byte storage quota (oldest removed first).
            let mut q_stmt = guard.conn.prepare(
                "SELECT id, file_name, size_bytes FROM photos ORDER BY created_at_unix DESC",
            )?;
            let rows = q_stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?.max(0) as u64,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;

            let mut total_bytes: u64 = 0;
            for (idx, (id, fname, sz)) in rows.into_iter().enumerate() {
                total_bytes = total_bytes.saturating_add(sz);
                if idx >= MAX_STORED_PHOTOS || total_bytes > MAX_TOTAL_STORAGE_BYTES {
                    guard.conn.execute("DELETE FROM photos WHERE id = ?1", params![id])?;
                    to_remove.push(fname);
                }
            }
        }

        let mut removed = 0usize;
        for f in to_remove {
            if let Ok(path) = self.safe_photo_path(&f) {
                match remove_file_checked(&path) {
                    Ok(()) => removed += 1,
                    Err(err) => tracing::warn!("failed to remove expired photo {}: {err}", path.display()),
                }
            }
        }
        Ok(removed)
    }

    fn safe_photo_path(&self, file_name: &str) -> Result<PathBuf> {
        if file_name.is_empty()
            || file_name.contains('/')
            || file_name.contains('\\')
            || file_name.contains("..")
            || !file_name.ends_with(".bin")
        {
            anyhow::bail!("invalid stored photo filename");
        }
        Ok(self.photos_dir.join(file_name))
    }

    #[cfg(test)]
    pub fn backdate_photo(&self, id: &str, unix_ts: i64) -> Result<()> {
        let guard = self.lock_inner()?;
        guard.conn.execute(
            "UPDATE photos SET created_at_unix = ?1 WHERE id = ?2",
            params![unix_ts, id],
        )?;
        Ok(())
    }

    #[cfg(test)]
    pub fn encrypted_file_path(&self, id: &str) -> PathBuf {
        self.photos_dir.join(format!("{id}.bin"))
    }
}

fn remove_file_checked(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("failed to delete {}", path.display())),
    }
}

/// Loads DPAPI-protected `photo.key`, transparently migrating legacy raw 32-byte keys.
/// Fails closed on corrupt/wrong-length files — NEVER overwrites an existing key (`SEC-25`).
fn load_or_create_key(path: &Path) -> Result<Zeroizing<[u8; 32]>> {
    if path.exists() {
        let (plain, was_legacy) = win_security::read_protected_secret(path, PHOTO_KEY_ENTROPY)
            .context("failed to read photo.key (fail-closed; refusing to overwrite)")?;
        if plain.len() != 32 {
            anyhow::bail!(
                "corrupt photo.key (expected 32 bytes, got {}); refusing to overwrite",
                plain.len()
            );
        }
        if was_legacy {
            win_security::migrate_legacy_secret(path, &plain, PHOTO_KEY_ENTROPY);
        }
        let mut key = Zeroizing::new([0u8; 32]);
        key.copy_from_slice(&plain);
        return Ok(key);
    }

    let mut key = Zeroizing::new([0u8; 32]);
    rand::thread_rng().fill_bytes(&mut key[..]);
    win_security::write_protected_secret(path, &key[..], PHOTO_KEY_ENTROPY)
        .context("failed to persist DPAPI-protected photo.key")?;
    Ok(key)
}
