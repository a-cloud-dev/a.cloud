use std::collections::HashMap;

use super::blobs::{BlobUpload, PluginBlob};
use super::{Capabilities, CapabilityError, CapabilityResult};

const PENDING: &str = "SELECT count(*), coalesce(sum(size), 0)::bigint FROM plugin_blobs
    WHERE tenant = $1 AND plugin_id = $2 AND uploaded_by = $3
      AND NOT is_kept AND NOT is_used";
const UNCLAIMED: &str = "SELECT id, name, media_type, size FROM plugin_blobs
    WHERE tenant = $1 AND plugin_id = $2 AND uploaded_by = $3 AND NOT is_kept AND id = ANY($4)";
const MARK_USED: &str = "UPDATE plugin_blobs SET is_used = true
    WHERE tenant = $1 AND plugin_id = $2 AND uploaded_by = $3 AND id = $4 AND NOT is_kept";
const FORGET_OLD_USED: &str = "DELETE FROM plugin_blobs WHERE id IN (
    SELECT id FROM (SELECT id, row_number() OVER newest AS place, sum(size) OVER newest AS total
        FROM plugin_blobs
        WHERE tenant = $1 AND plugin_id = $2 AND uploaded_by = $3 AND NOT is_kept AND is_used
        WINDOW newest AS (ORDER BY created_at DESC, id)) used
    WHERE place > $4 OR (total > $5 AND place > 1))";
const KEPT_FILE: &str = "SELECT blob, name, media_type, size FROM plugin_blobs
    WHERE tenant = $1 AND plugin_id = $2 AND id = $3 AND is_kept";

const DISCARD: &str = "DELETE FROM plugin_blobs
    WHERE tenant = $1 AND plugin_id = $2 AND uploaded_by = $3 AND id = $4 AND NOT is_kept";

const MAX_PENDING_FILES: i64 = 40;
const MAX_PENDING_BYTES: i64 = 256 * 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct Uploader<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub user: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct PluginFile {
    pub blob: String,
    pub name: String,
    pub media_type: String,
    pub size: i64,
}

#[derive(sqlx::FromRow)]
struct Unclaimed {
    id: String,
    name: String,
    media_type: String,
    size: i64,
}

impl Capabilities {
    pub async fn accept_upload(
        &self,
        by: Uploader<'_>,
        upload: BlobUpload,
    ) -> CapabilityResult<PluginBlob> {
        let (files, bytes): (i64, i64) = sqlx::query_as(PENDING)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(by.user)
            .fetch_one(&self.db)
            .await?;
        let size = i64::try_from(upload.size()).unwrap_or(i64::MAX);
        if files >= MAX_PENDING_FILES || bytes.saturating_add(size) > MAX_PENDING_BYTES {
            return Err(CapabilityError::Limit(
                "too many files wait to be used".into(),
            ));
        }
        self.store_upload((by.tenant, by.plugin), Some(by.user), upload)
            .await
    }

    pub async fn unclaimed_uploads(
        &self,
        by: Uploader<'_>,
        ids: &[String],
    ) -> CapabilityResult<Vec<PluginBlob>> {
        let rows: Vec<Unclaimed> = sqlx::query_as(UNCLAIMED)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(by.user)
            .bind(ids)
            .fetch_all(&self.db)
            .await?;
        let mut found: HashMap<String, Unclaimed> =
            rows.into_iter().map(|row| (row.id.clone(), row)).collect();
        ids.iter()
            .map(|id| {
                let row = found.remove(id).ok_or(CapabilityError::NotFound)?;
                Ok(PluginBlob {
                    id: row.id,
                    name: row.name,
                    media_type: row.media_type,
                    size: u64::try_from(row.size).unwrap_or_default(),
                })
            })
            .collect()
    }

    pub(super) async fn used_up(&self, by: Uploader<'_>, id: &str) {
        if let Err(error) = self.mark_used(by, id).await {
            tracing::warn!(%error, "a used upload counts as waiting until it is swept");
        }
    }

    async fn mark_used(&self, by: Uploader<'_>, id: &str) -> CapabilityResult<()> {
        sqlx::query(MARK_USED)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(by.user)
            .bind(id)
            .execute(&self.db)
            .await?;
        sqlx::query(FORGET_OLD_USED)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(by.user)
            .bind(MAX_PENDING_FILES)
            .bind(MAX_PENDING_BYTES)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn kept_file(
        &self,
        tenant: &str,
        plugin: &str,
        id: &str,
    ) -> CapabilityResult<Option<PluginFile>> {
        Ok(sqlx::query_as(KEPT_FILE)
            .bind(tenant)
            .bind(plugin)
            .bind(id)
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn discard_upload(&self, by: Uploader<'_>, id: &str) -> CapabilityResult<()> {
        sqlx::query(DISCARD)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(by.user)
            .bind(id)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
