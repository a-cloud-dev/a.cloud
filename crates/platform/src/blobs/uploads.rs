use std::collections::HashMap;

use super::reservations::{
    Held, MAX_PENDING_BYTES, MAX_PENDING_FILES, Reservations, waiting_is_full,
};
use super::staged::{BlobUpload, Joined};
use super::{AppBlobs, PluginBlob, broken};
use acloud_base::only;
use acloud_files::Entry;
use acloud_files::blobs::hold;
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult, audit};
use acloud_runtime::{Caller, Identity};
use serde_json::json;
use sqlx::PgConnection;

const PENDING: &str = "SELECT count(*), coalesce(sum(size), 0)::bigint FROM plugin_blobs
    WHERE tenant = $1 AND plugin_id = $2 AND uploaded_by = $3
      AND NOT is_kept AND NOT is_used";
const ONE_AT_A_TIME: &str = "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))";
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
const DISCARD: &str = "DELETE FROM plugin_blobs
    WHERE tenant = $1 AND plugin_id = $2 AND uploaded_by = $3 AND id = $4 AND NOT is_kept";

#[derive(Clone, Copy, Debug)]
pub struct Uploader<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub user: i64,
}

impl<'a> Uploader<'a> {
    pub fn of(plugin: &'a str, caller: &'a Caller) -> Option<Self> {
        let Identity::User(user) = &caller.identity else {
            return None;
        };
        Some(Self {
            tenant: caller.tenant.as_str(),
            plugin,
            user: user.parse().ok()?,
        })
    }
}

#[derive(sqlx::FromRow)]
struct Unclaimed {
    id: String,
    name: String,
    media_type: String,
    size: i64,
}

async fn pending<'e>(db: impl sqlx::PgExecutor<'e>, by: Uploader<'_>) -> CapabilityResult<Held> {
    let (files, bytes): (i64, i64) = sqlx::query_as(PENDING)
        .bind(by.tenant)
        .bind(by.plugin)
        .bind(by.user)
        .fetch_one(db)
        .await?;
    Ok(Held { files, bytes })
}

#[derive(Clone)]
pub struct Uploads {
    blobs: AppBlobs,
    reservations: Reservations,
}

impl Uploads {
    pub fn new(blobs: AppBlobs) -> Self {
        Self {
            blobs,
            reservations: Reservations::default(),
        }
    }

    pub(crate) const fn blobs(&self) -> &AppBlobs {
        &self.blobs
    }

    pub async fn start(
        &self,
        by: Uploader<'_>,
        name: &str,
        media_type: &str,
    ) -> CapabilityResult<BlobUpload> {
        let stored = pending(&self.blobs.db, by).await?;
        let owner = (by.tenant.to_owned(), by.plugin.to_owned(), by.user);
        let reservation = self.reservations.take(owner, stored)?;
        let upload = self.blobs.start(name, media_type)?;
        Ok(upload.reserving(reservation))
    }

    pub async fn accept(
        &self,
        by: Uploader<'_>,
        upload: BlobUpload,
    ) -> CapabilityResult<PluginBlob> {
        let joined = self.blobs.join(upload).await?;
        let mut tx = self.blobs.db.begin().await?;
        let taken = self.take(&mut tx, by, &[joined]).await?;
        tx.commit().await?;
        only(taken).map_err(broken)
    }

    pub async fn copies_of(
        &self,
        by: Uploader<'_>,
        entries: &[Entry],
    ) -> CapabilityResult<Vec<PluginBlob>> {
        let joined: Vec<Joined> = entries
            .iter()
            .map(Joined::sharing)
            .collect::<CapabilityResult<_>>()?;
        let mut tx = self.blobs.db.begin().await?;
        let taken = self.take(&mut tx, by, &joined).await?;
        for entry in entries {
            let what = json!({ "node": entry.node.id });
            let action = "component.file.copy";
            audit::record(&mut tx, Some(by.user), action, by.plugin, what).await?;
        }
        tx.commit().await?;
        Ok(taken)
    }

    async fn take(
        &self,
        tx: &mut PgConnection,
        by: Uploader<'_>,
        joined: &[Joined],
    ) -> CapabilityResult<Vec<PluginBlob>> {
        let hashes: Vec<&str> = joined.iter().map(Joined::hash).collect();
        hold(tx, &hashes).await.map_err(broken)?;
        sqlx::query(ONE_AT_A_TIME)
            .bind(format!("uploads|{}|{}|{}", by.tenant, by.plugin, by.user))
            .execute(&mut *tx)
            .await?;
        let waiting = pending(&mut *tx, by).await?;
        let count = i64::try_from(joined.len()).unwrap_or(i64::MAX);
        let bytes: i64 = joined.iter().map(Joined::size).sum();
        if waiting.files.saturating_add(count) > MAX_PENDING_FILES
            || waiting.bytes.saturating_add(bytes) > MAX_PENDING_BYTES
        {
            return Err(waiting_is_full());
        }
        let scope = (by.tenant, by.plugin);
        let mut stored = Vec::with_capacity(joined.len());
        for one in joined {
            stored.push(one.record(&mut *tx, scope, Some(by.user)).await?);
        }
        Ok(stored)
    }

    #[cfg(feature = "testing")]
    pub async fn waiting(&self, by: Uploader<'_>) -> CapabilityResult<i64> {
        Ok(pending(&self.blobs.db, by).await?.files)
    }

    pub async fn unclaimed(
        &self,
        by: Uploader<'_>,
        ids: &[String],
    ) -> CapabilityResult<Vec<PluginBlob>> {
        let rows: Vec<Unclaimed> = sqlx::query_as(UNCLAIMED)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(by.user)
            .bind(ids)
            .fetch_all(&self.blobs.db)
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

    pub(crate) async fn used_up(&self, by: Uploader<'_>, id: &str) {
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
            .execute(&self.blobs.db)
            .await?;
        sqlx::query(FORGET_OLD_USED)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(by.user)
            .bind(MAX_PENDING_FILES)
            .bind(MAX_PENDING_BYTES)
            .execute(&self.blobs.db)
            .await?;
        Ok(())
    }

    pub async fn discard(&self, by: Uploader<'_>, id: &str) -> CapabilityResult<()> {
        sqlx::query(DISCARD)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(by.user)
            .bind(id)
            .execute(&self.blobs.db)
            .await?;
        Ok(())
    }
}
