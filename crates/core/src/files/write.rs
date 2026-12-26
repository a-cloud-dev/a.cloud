use acloud_files::locks::Spot;
use std::sync::LazyLock;

use sqlx::PgConnection;

use super::limits::require_node_room;
use super::sql::assemble;
use super::txn::{Held, bump};
use super::{Condition, Files, Node, Permissions, Put, Written, read};
use crate::secret::unix_now;
use crate::{Error, Result};
use acloud_files::names::{validate_checksum, validate_name};

const MAX_VERSIONS: i64 = 20;

const INSERT_FILE: &str = include_str!("../../sql/files/insert_file.sql");

pub(crate) static EXISTING: LazyLock<String> =
    LazyLock::new(|| assemble(include_str!("../../sql/files/existing_child.sql")));

const OVERWRITE: &str = include_str!("../../sql/files/overwrite.sql");

pub(crate) fn mime_for(name: &str) -> String {
    mime_guess::from_path(name)
        .first_or_octet_stream()
        .to_string()
}

pub(crate) fn require_live_dir(parent: &Held) -> Result<()> {
    if parent.node.is_dir && parent.is_reachable {
        Ok(())
    } else {
        Err(Error::ParentMissing)
    }
}

const DROP_OLDEST_VERSIONS: &str = include_str!("../../sql/files/drop_oldest_versions.sql");

pub(crate) async fn quota_error(conn: &mut PgConnection, owner_id: i64) -> Error {
    let name: Result<Option<String>> =
        sqlx::query_scalar("SELECT name FROM team_folders WHERE account_id = $1")
            .bind(owner_id)
            .fetch_optional(conn)
            .await
            .map_err(Error::from);
    match name {
        Ok(Some(name)) => Error::TeamFolderFull(name),
        _ => Error::QuotaExceeded,
    }
}

pub(crate) async fn check_quota(conn: &mut PgConnection, owner_id: i64, extra: i64) -> Result<()> {
    if extra <= 0 {
        return Ok(());
    }
    let usage = read::usage(conn, owner_id).await?;
    let Some(quota) = usage.quota else {
        return Ok(());
    };
    let committed = usage
        .used
        .saturating_add(usage.trashed)
        .saturating_add(extra);
    if committed > quota {
        return Err(quota_error(conn, owner_id).await);
    }
    let overshoot = committed.saturating_add(usage.versions) - quota;
    if overshoot > 0 {
        sqlx::query(DROP_OLDEST_VERSIONS)
            .bind(owner_id)
            .bind(overshoot)
            .execute(conn)
            .await?;
    }
    Ok(())
}

fn check_condition(condition: &Condition, existing: Option<&Node>) -> Result<()> {
    match (condition, existing) {
        (Condition::None, _) | (Condition::MustNotExist, None) => Ok(()),
        (Condition::EtagIs(etag), Some(node)) if &node.etag == etag => Ok(()),
        _ => Err(Error::Changed),
    }
}

impl Files {
    pub async fn put(&self, user_id: i64, put: Put) -> Result<Written> {
        let written = self.try_put(user_id, &put).await?;
        let kind = if written.is_created {
            "created"
        } else {
            "updated"
        };
        self.record(written.entry.node.id, user_id, kind).await?;
        Ok(written)
    }

    async fn try_put(&self, user_id: i64, put: &Put) -> Result<Written> {
        let name = validate_name(&put.name)?;
        validate_checksum(put.checksum.as_deref())?;
        let mut locked = self.begin_locked(user_id, &[put.parent_id]).await?;
        let parent = locked.get(put.parent_id)?;
        parent.require(Permissions::READ)?;
        require_live_dir(parent)?;
        let (parent_bits, owner_id) = (parent.permissions(), parent.node.owner_id);
        let existing: Option<Node> = sqlx::query_as(EXISTING.as_str())
            .bind(put.parent_id)
            .bind(&name)
            .fetch_optional(&mut *locked.tx)
            .await?;
        check_condition(&put.condition, existing.as_ref())?;
        let spot = existing
            .as_ref()
            .map_or(Spot::NewIn(put.parent_id), |node| Spot::Node(node.id));
        self.require_unlocked(&mut locked, user_id, &[spot]).await?;
        if existing.as_ref().is_some_and(|node| node.is_dir) {
            return Err(Error::invalid("name", "a folder with this name exists"));
        }
        let needed = if existing.is_some() {
            Permissions::UPDATE
        } else {
            Permissions::CREATE
        };
        parent_bits.require(needed)?;
        let old_size = existing.as_ref().map_or(0, |node| node.size);
        let keeps_old = existing
            .as_ref()
            .is_some_and(|node| node.blob.as_deref() != Some(put.blob.hash.as_str()));
        let extra = put.blob.size - old_size + if keeps_old { old_size } else { 0 };
        check_quota(&mut locked.tx, owner_id, extra).await?;
        if existing.is_none() {
            require_node_room(&mut locked.tx, owner_id, 1).await?;
        }
        let id = self
            .store_node(
                &mut locked.tx,
                (owner_id, user_id),
                put,
                &name,
                existing.as_ref(),
            )
            .await?;
        bump(&mut locked.tx, put.parent_id, put.blob.size - old_size).await?;
        let entry = read::find(&mut locked.tx, user_id, id).await?;
        locked.tx.commit().await?;
        Ok(Written {
            entry,
            is_created: existing.is_none(),
        })
    }

    async fn store_node(
        &self,
        conn: &mut PgConnection,
        (owner_id, actor_id): (i64, i64),
        put: &Put,
        name: &str,
        existing: Option<&Node>,
    ) -> Result<i64> {
        let now = unix_now();
        let mtime = put.mtime.unwrap_or(now);
        let mime = mime_for(name);
        let Some(old) = existing else {
            return Ok(sqlx::query_scalar(INSERT_FILE)
                .bind(owner_id)
                .bind(put.parent_id)
                .bind(name)
                .bind(put.blob.size)
                .bind(&mime)
                .bind(&put.blob.hash)
                .bind(mtime)
                .bind(now)
                .bind(&put.checksum)
                .bind(actor_id)
                .fetch_one(conn)
                .await?);
        };
        sqlx::query(OVERWRITE)
            .bind(old.id)
            .bind(&put.blob.hash)
            .bind(put.blob.size)
            .bind(&mime)
            .bind(mtime)
            .bind(MAX_VERSIONS - 1)
            .bind(&put.checksum)
            .bind(actor_id)
            .bind(None::<i64>)
            .bind(None::<i64>)
            .execute(conn)
            .await?;
        Ok(old.id)
    }
}
