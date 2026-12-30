mod reservations;
mod staged;
mod uploads;
pub(crate) mod wire;

pub use staged::{BlobUpload, MAX_UPLOAD_BYTES};
pub use uploads::{Uploader, Uploads};

use std::collections::HashSet;

use futures_util::TryStreamExt;
use serde_json::json;
use sqlx::PgPool;

use crate::work::Effect;
use acloud_files::blobs::{Blobs, StoredBlob};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

const FIND: &str = "SELECT id, blob, name, media_type, size, is_borrowed FROM plugin_blobs
    WHERE id = $1 AND tenant = $2 AND plugin_id = $3 AND (is_kept OR id = ANY($4))";
const KEPT_BYTES: &str = "SELECT coalesce(sum(size), 0)::bigint
    + (SELECT coalesce(sum(bytes), 0)::bigint FROM plugin_live_documents
       WHERE plugin_id = $1 AND tenant = $2)
    FROM plugin_blobs
    WHERE plugin_id = $1 AND tenant = $2 AND is_kept AND id <> $3";
const DROP_UNKEPT: &str = "DELETE FROM plugin_blobs
    WHERE NOT is_kept AND (id = ANY($1) OR (id = ANY($2) AND is_used))";
const DROP_ABANDONED: &str = "DELETE FROM plugin_blobs WHERE NOT is_kept AND created_at < $1";

const KEPT: &str = "SELECT blob, name, media_type, size FROM plugin_blobs
    WHERE tenant = $1 AND plugin_id = $2 AND id = $3 AND is_kept";

const NOT_KEPT: &str = "SELECT named FROM unnest($3::text[]) AS named
    WHERE NOT EXISTS (SELECT 1 FROM plugin_blobs
        WHERE id = named AND tenant = $1 AND plugin_id = $2 AND is_kept)";

const MAX_KEPT: i64 = 5 * 1024 * 1024 * 1024;
const MAX_UNKEPT_PER_CALL: u64 = 512 * 1024 * 1024;
pub(crate) const MAX_READ: u32 = 1024 * 1024;
const ABANDONED_AFTER_SECONDS: i64 = 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginBlob {
    pub id: String,
    pub name: String,
    pub media_type: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct PluginFile {
    pub blob: String,
    pub name: String,
    pub media_type: String,
    pub size: i64,
}

#[derive(Debug, Default)]
pub struct CallBlobs {
    given: Vec<String>,
    own: HashSet<String>,
    released: HashSet<String>,
    bytes: u64,
    borrowed: usize,
}

#[derive(sqlx::FromRow)]
struct Found {
    id: String,
    blob: String,
    name: String,
    media_type: String,
    size: i64,
    is_borrowed: bool,
}

impl Found {
    fn shown(self) -> PluginBlob {
        PluginBlob {
            id: self.id,
            name: self.name,
            media_type: self.media_type,
            size: u64::try_from(self.size).unwrap_or_default(),
        }
    }
}

pub(crate) fn broken(error: impl std::fmt::Display) -> CapabilityError {
    tracing::error!(%error, "a plugin blob cannot be moved");
    CapabilityError::Unavailable
}

impl CallBlobs {
    pub fn given(ids: Vec<String>) -> Self {
        Self {
            given: ids,
            ..Self::default()
        }
    }

    pub(crate) fn ids(&self) -> Vec<String> {
        let mine = self.own.iter().chain(&self.released);
        mine.chain(&self.given).cloned().collect()
    }

    fn temporary(&self) -> Vec<String> {
        self.own.iter().cloned().collect()
    }

    fn given_back(&self) -> Vec<String> {
        self.released.iter().cloned().collect()
    }

    pub(crate) fn borrowed(&self) -> usize {
        self.borrowed
    }

    pub(crate) fn borrow(&mut self, id: &str) {
        self.borrowed += 1;
        self.own.insert(id.to_owned());
    }

    pub(crate) fn released(&mut self, id: &str) {
        self.released.insert(id.to_owned());
    }
}

#[derive(Clone)]
pub struct AppBlobs {
    pub(crate) db: PgPool,
    pub(crate) store: Blobs,
}

impl AppBlobs {
    pub const fn new(db: PgPool, store: Blobs) -> Self {
        Self { db, store }
    }

    pub(crate) async fn whole(
        &self,
        by: &Invocation,
        id: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<Vec<u8>> {
        let found = self.row(by, id, call).await?;
        let stream = self
            .store
            .read(&found.blob, 0..u64::MAX)
            .await
            .map_err(broken)?;
        let chunks: Vec<_> = stream.try_collect().await.map_err(broken)?;
        Ok(chunks.concat())
    }

    pub async fn finish(
        &self,
        by: &Invocation,
        upload: BlobUpload,
        call: &mut CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        if call.bytes.saturating_add(upload.size()) > MAX_UNKEPT_PER_CALL {
            return Err(CapabilityError::Limit(
                "one call uploads 512 MiB at most".into(),
            ));
        }
        let size = upload.size();
        let scope = (by.tenant.as_str(), by.plugin.as_str());
        let stored = self.keep_upload(scope, upload).await?;
        call.own.insert(stored.id.clone());
        call.bytes += size;
        Ok(stored)
    }

    pub(crate) async fn made(
        &self,
        by: &Invocation,
        id: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<Option<PluginFile>> {
        if !call.own.contains(id) {
            return Ok(None);
        }
        let found = self.row(by, id, call).await?;
        Ok(Some(PluginFile {
            blob: found.blob,
            name: found.name,
            media_type: found.media_type,
            size: found.size,
        }))
    }

    async fn row(&self, by: &Invocation, id: &str, call: &CallBlobs) -> CapabilityResult<Found> {
        sqlx::query_as(FIND)
            .bind(id)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(call.ids())
            .fetch_optional(&self.db)
            .await?
            .ok_or(CapabilityError::NotFound)
    }

    pub async fn find(
        &self,
        by: &Invocation,
        id: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        Ok(self.row(by, id, call).await?.shown())
    }

    pub async fn read(
        &self,
        by: &Invocation,
        id: &str,
        range: (u64, u32),
        call: &CallBlobs,
    ) -> CapabilityResult<Vec<u8>> {
        let found = self.row(by, id, call).await?;
        let size = u64::try_from(found.size).unwrap_or_default();
        let (offset, length) = range;
        let length = u64::from(length.min(MAX_READ)).min(size.saturating_sub(offset));
        if length == 0 {
            return Ok(Vec::new());
        }
        let blobs = &self.store;
        let stream = blobs
            .read(&found.blob, offset..offset.saturating_add(length))
            .await
            .map_err(broken)?;
        let chunks: Vec<_> = stream.try_collect().await.map_err(broken)?;
        Ok(chunks.concat())
    }

    pub(crate) async fn stored(
        &self,
        by: &Invocation,
        id: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<StoredBlob> {
        let found = self.row(by, id, call).await?;
        Ok(StoredBlob {
            hash: found.blob,
            size: found.size,
        })
    }

    pub(crate) async fn keepable(
        &self,
        by: &Invocation,
        id: &str,
        call: &CallBlobs,
        waiting: u64,
    ) -> CapabilityResult<Effect> {
        let found = self.row(by, id, call).await?;
        if found.is_borrowed {
            return Err(CapabilityError::Denied);
        }
        let kept: i64 = sqlx::query_scalar(KEPT_BYTES)
            .bind(&by.plugin)
            .bind(&by.tenant)
            .bind(id)
            .fetch_one(&self.db)
            .await?;
        let waiting = i64::try_from(waiting).unwrap_or(i64::MAX);
        if kept.saturating_add(found.size).saturating_add(waiting) > MAX_KEPT {
            return Err(CapabilityError::Limit(
                "the plugin keeps 5 GiB at most".into(),
            ));
        }
        let payload = json!({ "size": found.size });
        Ok(Effect::new("keep", "keep", Some(found.id), payload))
    }

    pub(crate) async fn releasable(
        &self,
        by: &Invocation,
        id: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<Effect> {
        let found = self.row(by, id, call).await?;
        Ok(Effect::new("release", "release", Some(found.id), json!({})))
    }

    pub async fn close(&self, call: &CallBlobs) -> CapabilityResult<()> {
        if call.own.is_empty() && call.released.is_empty() {
            return Ok(());
        }
        sqlx::query(DROP_UNKEPT)
            .bind(call.temporary())
            .bind(call.given_back())
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub(crate) async fn drop_abandoned(&self, now: i64) -> CapabilityResult<()> {
        sqlx::query(DROP_ABANDONED)
            .bind(now - ABANDONED_AFTER_SECONDS)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn not_kept(
        &self,
        tenant: &str,
        plugin: &str,
        ids: &[&str],
    ) -> CapabilityResult<Vec<String>> {
        Ok(sqlx::query_scalar(NOT_KEPT)
            .bind(tenant)
            .bind(plugin)
            .bind(ids)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn kept(
        &self,
        tenant: &str,
        plugin: &str,
        id: &str,
    ) -> CapabilityResult<Option<PluginFile>> {
        Ok(sqlx::query_as(KEPT)
            .bind(tenant)
            .bind(plugin)
            .bind(id)
            .fetch_optional(&self.db)
            .await?)
    }
}
