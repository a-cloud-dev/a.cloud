use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use futures_util::TryStreamExt;
use serde_json::json;
use tempfile::NamedTempFile;
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

use super::work::Effect;
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::Blobs;
use crate::blobs::StoredBlob;
use crate::secret::{random_token, unix_now};

const INSERT: &str = "INSERT INTO plugin_blobs
    (id, tenant, plugin_id, blob, name, media_type, size, created_at, uploaded_by)
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)";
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

const MAX_NAME: usize = 255;
const MAX_MEDIA_TYPE: usize = 127;
pub const MAX_UPLOAD_BYTES: u64 = 256 * 1024 * 1024;
const MAX_KEPT: i64 = 5 * 1024 * 1024 * 1024;
const MAX_UNKEPT_PER_CALL: u64 = 512 * 1024 * 1024;
const MAX_READ: u32 = 1024 * 1024;
const ABANDONED_AFTER_SECONDS: i64 = 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginBlob {
    pub id: String,
    pub name: String,
    pub media_type: String,
    pub size: u64,
}

pub struct BlobUpload {
    file: File,
    staged: NamedTempFile,
    name: String,
    media_type: String,
    size: u64,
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

fn broken(error: impl std::fmt::Display) -> CapabilityError {
    tracing::error!(%error, "a plugin blob cannot be moved");
    CapabilityError::Unavailable
}

fn is_label(text: &str, longest: usize) -> bool {
    !text.is_empty() && text.len() <= longest && !text.chars().any(char::is_control)
}

impl BlobUpload {
    fn start_in(directory: &Path, name: &str, media_type: &str) -> CapabilityResult<Self> {
        if !is_label(name, MAX_NAME) || !is_label(media_type, MAX_MEDIA_TYPE) {
            return Err(CapabilityError::Invalid(
                "a blob has a name and a media type".into(),
            ));
        }
        let staged = NamedTempFile::new_in(directory).map_err(broken)?;
        let file = File::from_std(staged.reopen().map_err(broken)?);
        Ok(Self {
            file,
            staged,
            name: name.to_owned(),
            media_type: media_type.to_owned(),
            size: 0,
        })
    }

    pub(super) fn size(&self) -> u64 {
        self.size
    }

    pub async fn write(&mut self, chunk: &[u8]) -> CapabilityResult<()> {
        let size = self.size.saturating_add(chunk.len() as u64);
        if size > MAX_UPLOAD_BYTES {
            return Err(CapabilityError::Limit("a blob is 256 MiB at most".into()));
        }
        self.file.write_all(chunk).await.map_err(broken)?;
        self.size = size;
        Ok(())
    }
}

impl CallBlobs {
    pub fn given(ids: Vec<String>) -> Self {
        Self {
            given: ids,
            ..Self::default()
        }
    }

    pub(super) fn ids(&self) -> Vec<String> {
        let mine = self.own.iter().chain(&self.released);
        mine.chain(&self.given).cloned().collect()
    }

    fn temporary(&self) -> Vec<String> {
        self.own.iter().cloned().collect()
    }

    fn given_back(&self) -> Vec<String> {
        self.released.iter().cloned().collect()
    }

    pub(super) fn borrowed(&self) -> usize {
        self.borrowed
    }

    pub(super) fn borrow(&mut self, id: &str) {
        self.borrowed += 1;
        self.own.insert(id.to_owned());
    }

    pub(super) fn released(&mut self, id: &str) {
        self.released.insert(id.to_owned());
    }
}

impl Capabilities {
    pub fn with_blobs(self, blobs: Arc<Blobs>) -> Self {
        Self {
            blobs: Some(blobs),
            ..self
        }
    }

    pub(super) async fn blob_bytes(
        &self,
        invocation: &Invocation,
        id: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<Vec<u8>> {
        let found = self.find_blob(invocation, id, call).await?;
        let stream = self
            .blobs()?
            .read(&found.blob, 0, u64::MAX)
            .await
            .map_err(broken)?;
        let chunks: Vec<_> = stream.try_collect().await.map_err(broken)?;
        Ok(chunks.concat())
    }

    pub(super) async fn blob_file(
        &self,
        invocation: &Invocation,
        id: &str,
        call: &CallBlobs,
        most: i64,
    ) -> CapabilityResult<(String, String, Vec<u8>)> {
        let found = self.find_blob(invocation, id, call).await?;
        if found.size > most {
            return Err(CapabilityError::Limit(format!(
                "a file has at most {most} bytes here"
            )));
        }
        let bytes = self.blob_bytes(invocation, id, call).await?;
        Ok((found.name, found.media_type, bytes))
    }

    pub(super) fn blobs(&self) -> CapabilityResult<&Blobs> {
        self.blobs.as_deref().ok_or(CapabilityError::Unavailable)
    }

    pub fn start_upload(&self, name: &str, media_type: &str) -> CapabilityResult<BlobUpload> {
        BlobUpload::start_in(self.blobs()?.staging_directory(), name, media_type)
    }

    pub async fn finish_upload(
        &self,
        invocation: &Invocation,
        upload: BlobUpload,
        call: &mut CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        if call.bytes.saturating_add(upload.size) > MAX_UNKEPT_PER_CALL {
            return Err(CapabilityError::Limit(
                "one call uploads 512 MiB at most".into(),
            ));
        }
        let size = upload.size;
        let scope = (invocation.tenant.as_str(), invocation.plugin.as_str());
        let stored = self.store_upload(scope, None, upload).await?;
        call.own.insert(stored.id.clone());
        call.bytes += size;
        Ok(stored)
    }

    pub(super) async fn store_upload(
        &self,
        (tenant, plugin): (&str, &str),
        uploaded_by: Option<i64>,
        mut upload: BlobUpload,
    ) -> CapabilityResult<PluginBlob> {
        upload.file.flush().await.map_err(broken)?;
        let part = upload.staged.path().to_path_buf();
        let stored = self.blobs()?.join(&[part], None).await.map_err(broken)?;
        let id = random_token(32);
        sqlx::query(INSERT)
            .bind(&id)
            .bind(tenant)
            .bind(plugin)
            .bind(&stored.hash)
            .bind(&upload.name)
            .bind(&upload.media_type)
            .bind(stored.size)
            .bind(unix_now())
            .bind(uploaded_by)
            .execute(&self.db)
            .await?;
        Ok(PluginBlob {
            id,
            name: upload.name,
            media_type: upload.media_type,
            size: upload.size,
        })
    }

    async fn find_blob(
        &self,
        invocation: &Invocation,
        id: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<Found> {
        sqlx::query_as(FIND)
            .bind(id)
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(call.ids())
            .fetch_optional(&self.db)
            .await?
            .ok_or(CapabilityError::NotFound)
    }

    pub async fn blob(
        &self,
        invocation: &Invocation,
        id: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        Ok(self.find_blob(invocation, id, call).await?.shown())
    }

    pub async fn read_blob(
        &self,
        invocation: &Invocation,
        id: &str,
        range: (u64, u32),
        call: &CallBlobs,
    ) -> CapabilityResult<Vec<u8>> {
        let found = self.find_blob(invocation, id, call).await?;
        let size = u64::try_from(found.size).unwrap_or_default();
        let (offset, length) = range;
        let length = u64::from(length.min(MAX_READ)).min(size.saturating_sub(offset));
        if length == 0 {
            return Ok(Vec::new());
        }
        let blobs = self.blobs()?;
        let stream = blobs
            .read(&found.blob, offset, length)
            .await
            .map_err(broken)?;
        let chunks: Vec<_> = stream.try_collect().await.map_err(broken)?;
        Ok(chunks.concat())
    }

    pub(super) async fn stored(
        &self,
        invocation: &Invocation,
        id: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<StoredBlob> {
        let found = self.find_blob(invocation, id, call).await?;
        Ok(StoredBlob {
            hash: found.blob,
            size: found.size,
        })
    }

    pub(super) async fn keepable(
        &self,
        invocation: &Invocation,
        id: &str,
        call: &CallBlobs,
        waiting: u64,
    ) -> CapabilityResult<Effect> {
        let found = self.find_blob(invocation, id, call).await?;
        if found.is_borrowed {
            return Err(CapabilityError::Denied);
        }
        let kept: i64 = sqlx::query_scalar(KEPT_BYTES)
            .bind(&invocation.plugin)
            .bind(&invocation.tenant)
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

    pub(super) async fn releasable(
        &self,
        invocation: &Invocation,
        id: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<Effect> {
        let found = self.find_blob(invocation, id, call).await?;
        Ok(Effect::new("release", "release", Some(found.id), json!({})))
    }

    pub async fn drop_unkept(&self, call: &CallBlobs) -> CapabilityResult<()> {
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

    pub(super) async fn drop_abandoned_blobs(&self, now: i64) -> CapabilityResult<()> {
        sqlx::query(DROP_ABANDONED)
            .bind(now - ABANDONED_AFTER_SECONDS)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::BlobUpload;

    #[tokio::test]
    async fn an_upload_waits_in_the_directory_of_the_blob_store() {
        let directory = tempfile::tempdir().expect("a directory");
        let mut upload =
            BlobUpload::start_in(directory.path(), "a.bin", "application/octet-stream")
                .expect("an upload");

        upload.write(b"four").await.expect("written");

        assert_eq!(upload.staged.path().parent(), Some(directory.path()));
    }
}
