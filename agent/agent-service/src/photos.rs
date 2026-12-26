//! Encrypted photo storage (AES-256-GCM at rest), retention pruning,
//! and wrong-password Event ID 4625 cooldown tracking.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{Context, Result};
use chrono::Utc;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const DEFAULT_RETENTION_DAYS: i64 = 14;
pub const WRONG_PASSWORD_COOLDOWN_SECS: i64 = 30;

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

struct Inner {
    conn: Connection,
    last_wrong_password_capture: Option<i64>,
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
        let cipher = Aes256Gcm::new_from_slice(&key).expect("valid 32-byte AES-256 key");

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

    /// Encrypts `jpeg_bytes` with AES-256-GCM (random 96-bit nonce prepended) and stores metadata.
    pub fn save_photo(
        &self,
        source: PhotoSource,
        jpeg_bytes: &[u8],
        note: &str,
        notice_shown: bool,
    ) -> Result<Option<PhotoMeta>> {
        let now = Utc::now().timestamp();
        let mut guard = self.inner.lock().expect("photo store lock poisoned");

        if source == PhotoSource::WrongPassword {
            if let Some(prev) = guard.last_wrong_password_capture {
                if (now - prev) < WRONG_PASSWORD_COOLDOWN_SECS {
                    return Ok(None);
                }
            }
            guard.last_wrong_password_capture = Some(now);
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
            .encrypt(nonce, jpeg_bytes)
            .map_err(|_| anyhow::anyhow!("AES-256-GCM encryption failed"))?;

        let mut blob = Vec::with_capacity(12 + ciphertext.len());
        blob.extend_from_slice(&nonce_bytes);
        blob.extend_from_slice(&ciphertext);

        let full_path = self.photos_dir.join(&file_name);
        fs::write(&full_path, &blob)
            .with_context(|| format!("failed to write encrypted photo {}", full_path.display()))?;

        guard.conn.execute(
            "INSERT INTO photos (id, source, created_at_unix, size_bytes, note, notice_shown, file_name)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                source.as_str(),
                now,
                jpeg_bytes.len() as i64,
                note,
                notice_shown as i64,
                file_name,
            ],
        )?;

        Ok(Some(PhotoMeta {
            id,
            source,
            created_at_unix: now,
            size_bytes: jpeg_bytes.len(),
            note: note.to_string(),
            notice_shown,
        }))
    }

    pub fn list_photos(&self) -> Result<Vec<PhotoMeta>> {
        let guard = self.inner.lock().expect("photo store lock poisoned");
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
        let file_name: Option<String> = {
            let guard = self.inner.lock().expect("photo store lock poisoned");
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
        let blob = fs::read(self.photos_dir.join(file_name))?;
        if blob.len() < 12 {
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
        let file_name: Option<String> = {
            let guard = self.inner.lock().expect("photo store lock poisoned");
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
            let _ = fs::remove_file(self.photos_dir.join(name));
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Deletes photos older than `retention_days` from both SQLite and disk.
    pub fn prune_older_than_days(&self, retention_days: i64) -> Result<usize> {
        let cutoff = Utc::now().timestamp() - retention_days.max(1) * 86_400;
        let files: Vec<String> = {
            let guard = self.inner.lock().expect("photo store lock poisoned");
            let mut stmt = guard
                .conn
                .prepare("SELECT file_name FROM photos WHERE created_at_unix < ?1")?;
            let list = stmt
                .query_map(params![cutoff], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            guard
                .conn
                .execute("DELETE FROM photos WHERE created_at_unix < ?1", params![cutoff])?;
            list
        };
        let count = files.len();
        for f in files {
            let _ = fs::remove_file(self.photos_dir.join(f));
        }
        Ok(count)
    }

    #[cfg(test)]
    pub fn backdate_photo(&self, id: &str, unix_ts: i64) -> Result<()> {
        let guard = self.inner.lock().expect("photo store lock poisoned");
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

fn load_or_create_key(path: &Path) -> Result<[u8; 32]> {
    if path.exists() {
        let bytes = fs::read(path).context("failed to read photo.key")?;
        if bytes.len() == 32 {
            let mut key = [0u8; 32];
            key.copy_from_slice(&bytes);
            return Ok(key);
        }
    }
    let mut key = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut key);
    fs::write(path, key).context("failed to persist photo.key")?;
    Ok(key)
}
