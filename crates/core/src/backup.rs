mod blobs;
mod dump;
mod restore;
mod secure;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::Blobs;

pub const FORMAT: u32 = 1;
const MANIFEST: &str = "manifest.json";
const TABLES_DIR: &str = "tables";
const BLOBS_DIR: &str = "blobs";
const BLOB_LIST: &str = "blobs.txt";
const KEY_FILE: &str = "app.key";
pub(crate) const BACKUP_LOCK: (i32, i32) = (0x6163_6c64, 3);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableEntry {
    pub name: String,
    pub rows: i64,
    pub bytes: u64,
    pub blake3: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub created_at: i64,
    pub migrations: Vec<i64>,
    pub tables: Vec<TableEntry>,
    pub plugin_tables: Vec<TableEntry>,
    pub blob_count: u64,
    pub blob_bytes: u64,
    pub key_fingerprint: String,
    pub key_included: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Restored {
    pub tables: usize,
    pub rows: i64,
    pub blobs: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct AppKey<'a> {
    pub value: &'a str,
    pub from_environment: bool,
}

pub fn fingerprint(key: &str) -> String {
    blake3::hash(key.as_bytes()).to_hex()[..16].to_owned()
}

#[derive(Clone)]
pub struct Backups {
    db: PgPool,
    blobs: Arc<Blobs>,
    data: PathBuf,
}

pub struct SweepHold {
    _connection: sqlx::PgConnection,
}

impl Backups {
    pub(crate) const fn new(db: PgPool, blobs: Arc<Blobs>, data: PathBuf) -> Self {
        Self { db, blobs, data }
    }

    pub async fn hold_sweep(&self) -> crate::Result<SweepHold> {
        let mut connection = self.db.acquire().await?.detach();
        sqlx::query("SET lock_timeout = 0")
            .execute(&mut connection)
            .await?;
        sqlx::query("SELECT pg_advisory_lock($1, $2)")
            .bind(BACKUP_LOCK.0)
            .bind(BACKUP_LOCK.1)
            .execute(&mut connection)
            .await?;
        Ok(SweepHold {
            _connection: connection,
        })
    }
}

pub(crate) fn key_path(dir: &Path) -> PathBuf {
    dir.join(KEY_FILE)
}

pub(crate) fn manifest_path(dir: &Path) -> PathBuf {
    dir.join(MANIFEST)
}

pub(crate) fn table_path(dir: &Path, table: &str) -> PathBuf {
    dir.join(TABLES_DIR).join(format!("{table}.copy"))
}

pub(crate) fn blob_path(dir: &Path, hash: &str) -> PathBuf {
    dir.join(BLOBS_DIR).join(&hash[..2]).join(hash)
}

pub(crate) fn blob_list_path(dir: &Path) -> PathBuf {
    dir.join(BLOB_LIST)
}
