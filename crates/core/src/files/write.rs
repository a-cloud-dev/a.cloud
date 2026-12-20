use std::sync::LazyLock;

use sqlx::PgConnection;

use super::design_checkpoint::{self, DesignCheckpoint};
use super::limits::{require_depth, require_node_room};
use super::names::{validate_checksum, validate_name};
use super::sql::assemble;
use super::txn::{Held, bump, mark_dead};
use super::{Condition, Entry, Files, Node, Permissions, Put, Written, read, record_in};
use crate::blobs::StoredBlob;
use crate::locks::Probe;
use crate::secret::unix_now;
use crate::{Error, Result};

const MAX_VERSIONS: i64 = 20;
const DIR_MIME: &str = "httpd/unix-directory";

const INSERT_DIR: &str = include_str!("../../sql/files/insert_dir.sql");

const INSERT_FILE: &str = include_str!("../../sql/files/insert_file.sql");

pub(crate) static EXISTING: LazyLock<String> =
    LazyLock::new(|| assemble(include_str!("../../sql/files/existing_child.sql")));

const OVERWRITE: &str = include_str!("../../sql/files/overwrite.sql");

const OVERWRITE_DRAFT: &str = include_str!("../../sql/files/overwrite_draft.sql");

const DRAFT_STATE: &str = "SELECT draft_by, draft_at FROM nodes WHERE id = $1";

pub(crate) fn mime_for(name: &str) -> String {
    if name
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("figcraft"))
    {
        return "application/vnd.figcraft+zip".to_owned();
    }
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

const SET_MTIME: &str = include_str!("../../sql/files/set_mtime.sql");

impl Files {
    pub async fn set_mtime(&self, user_id: i64, node_id: i64, mtime: i64) -> Result<Entry> {
        let mut locked = self.begin_locked(user_id, &[node_id]).await?;
        let held = locked.get(node_id)?.clone();
        held.require(Permissions::UPDATE)?;
        let Some(parent_id) = held.node.parent_id.filter(|_| held.is_reachable) else {
            return Err(Error::NotFound);
        };
        self.require_unlocked(&mut locked, user_id, &[Probe::node(node_id)])
            .await?;
        sqlx::query(SET_MTIME)
            .bind(node_id)
            .bind(mtime)
            .execute(&mut *locked.tx)
            .await?;
        bump(&mut locked.tx, parent_id, 0).await?;
        let entry = read::find(&mut locked.tx, user_id, node_id).await?;
        locked.tx.commit().await?;
        Ok(entry)
    }

    pub async fn create_dir(&self, user_id: i64, parent_id: i64, name: &str) -> Result<Entry> {
        let name = validate_name(name)?;
        let name = name.as_str();
        let mut locked = self.begin_locked(user_id, &[parent_id]).await?;
        let parent = locked.get(parent_id)?;
        parent.require(Permissions::CREATE)?;
        require_live_dir(parent)?;
        let owner_id = parent.node.owner_id;
        self.require_unlocked(&mut locked, user_id, &[Probe::creating_in(parent_id)])
            .await?;
        require_depth(&mut locked.tx, parent_id, 0).await?;
        require_node_room(&mut locked.tx, owner_id, 1).await?;
        let now = unix_now();
        let id: i64 = sqlx::query_scalar(INSERT_DIR)
            .bind(owner_id)
            .bind(parent_id)
            .bind(name)
            .bind(DIR_MIME)
            .bind(now)
            .bind(user_id)
            .fetch_one(&mut *locked.tx)
            .await
            .map_err(|error| Error::from(error).or_exists(name))?;
        bump(&mut locked.tx, parent_id, 0).await?;
        record_in(&mut locked.tx, id, user_id, "created", None).await?;
        let entry = read::find(&mut locked.tx, user_id, id).await?;
        locked.tx.commit().await?;
        Ok(entry)
    }

    pub async fn put(&self, user_id: i64, put: Put) -> Result<Written> {
        self.put_in(user_id, put, None).await
    }

    pub async fn put_session(&self, user_id: i64, put: Put, session: Session) -> Result<Written> {
        self.put_in(user_id, put, Some(session)).await
    }

    pub async fn save_node(
        &self,
        user_id: i64,
        node_id: i64,
        blob: StoredBlob,
        expected_etag: &str,
        session: Session,
    ) -> Result<Written> {
        self.save_checked_node(user_id, node_id, blob, expected_etag, session, None)
            .await
    }

    pub async fn save_design_node(
        &self,
        user_id: i64,
        node_id: i64,
        blob: StoredBlob,
        expected_etag: &str,
        session: Session,
        checkpoint: &DesignCheckpoint,
    ) -> Result<Written> {
        self.save_checked_node(
            user_id,
            node_id,
            blob,
            expected_etag,
            session,
            Some(checkpoint),
        )
        .await
    }

    async fn save_checked_node(
        &self,
        user_id: i64,
        node_id: i64,
        blob: StoredBlob,
        expected_etag: &str,
        session: Session,
        checkpoint: Option<&DesignCheckpoint>,
    ) -> Result<Written> {
        let hash = blob.hash.clone();
        let saved = self
            .try_save_node(user_id, node_id, blob, expected_etag, session, checkpoint)
            .await;
        match &saved {
            Err(_) => mark_dead(&self.db, &hash).await,
            Ok((_, Some(replaced))) => mark_dead(&self.db, replaced).await,
            Ok(_) => {}
        }
        let written = saved.map(|(written, _)| written)?;
        self.record(written.entry.node.id, user_id, "updated", None)
            .await?;
        Ok(written)
    }

    async fn try_save_node(
        &self,
        user_id: i64,
        node_id: i64,
        blob: StoredBlob,
        expected_etag: &str,
        session: Session,
        checkpoint: Option<&DesignCheckpoint>,
    ) -> Result<(Written, Option<String>)> {
        let mut locked = self.begin_locked(user_id, &[node_id]).await?;
        let held = locked.get(node_id)?;
        held.require(Permissions::UPDATE)?;
        let node = held.node.clone();
        let parent_id = node
            .parent_id
            .filter(|_| held.is_reachable && !node.is_dir && node.trashed_at.is_none())
            .ok_or(Error::NotFound)?;
        if let Some(state) = checkpoint {
            design_checkpoint::require_native(&node)?;
            self.require_design_access(user_id, node_id, true).await?;
            state.validate()?;
        }
        if node.etag != expected_etag {
            return Err(Error::Changed);
        }
        self.require_unlocked(&mut locked, user_id, &[Probe::node(node_id)])
            .await?;
        let keeps_old = node.blob.as_deref() != Some(blob.hash.as_str());
        let extra = blob.size - node.size + if keeps_old { node.size } else { 0 };
        check_quota(&mut locked.tx, node.owner_id, extra).await?;
        let size = blob.size;
        let put = Put::new(parent_id, node.name.clone(), blob);
        let (id, replaced) = self
            .store_node(
                &mut locked.tx,
                (node.owner_id, user_id),
                &put,
                &node.name,
                Some(&node),
                Some(session),
            )
            .await?;
        bump(&mut locked.tx, parent_id, size - node.size).await?;
        let entry = read::find(&mut locked.tx, user_id, id).await?;
        if let Some(state) = checkpoint {
            design_checkpoint::save(&mut locked.tx, &node, &entry.node, state).await?;
        }
        locked.tx.commit().await?;
        let written = Written {
            entry,
            is_created: false,
        };
        Ok((written, replaced))
    }

    async fn put_in(&self, user_id: i64, put: Put, session: Option<Session>) -> Result<Written> {
        let written = self.try_put(user_id, &put, session).await;
        match &written {
            Err(_) => mark_dead(&self.db, &put.blob.hash).await,
            Ok((_, Some(replaced))) => mark_dead(&self.db, replaced).await,
            Ok(_) => {}
        }
        let written = written.map(|(written, _)| written)?;
        let kind = if written.is_created {
            "created"
        } else {
            "updated"
        };
        self.record(written.entry.node.id, user_id, kind, None)
            .await?;
        Ok(written)
    }

    async fn try_put(
        &self,
        user_id: i64,
        put: &Put,
        session: Option<Session>,
    ) -> Result<(Written, Option<String>)> {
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
        let probe = existing
            .as_ref()
            .map_or(Probe::creating_in(put.parent_id), |node| {
                Probe::node(node.id)
            });
        self.require_unlocked(&mut locked, user_id, &[probe])
            .await?;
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
        let (id, replaced) = self
            .store_node(
                &mut locked.tx,
                (owner_id, user_id),
                put,
                &name,
                existing.as_ref(),
                session,
            )
            .await?;
        bump(&mut locked.tx, put.parent_id, put.blob.size - old_size).await?;
        let entry = read::find(&mut locked.tx, user_id, id).await?;
        locked.tx.commit().await?;
        let written = Written {
            entry,
            is_created: existing.is_none(),
        };
        Ok((written, replaced))
    }

    async fn store_node(
        &self,
        conn: &mut PgConnection,
        (owner_id, actor_id): (i64, i64),
        put: &Put,
        name: &str,
        existing: Option<&Node>,
        session: Option<Session>,
    ) -> Result<(i64, Option<String>)> {
        let now = unix_now();
        let mtime = put.mtime.unwrap_or(now);
        let mime = mime_for(name);
        let Some(old) = existing else {
            return Ok((
                sqlx::query_scalar(INSERT_FILE)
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
                    .await?,
                None,
            ));
        };
        if let Some(session) = session
            && self
                .continues_draft(conn, old.id, actor_id, session, now)
                .await?
        {
            let replaced: Option<String> = sqlx::query_scalar(OVERWRITE_DRAFT)
                .bind(old.id)
                .bind(&put.blob.hash)
                .bind(put.blob.size)
                .bind(&mime)
                .bind(mtime)
                .bind(&put.checksum)
                .bind(actor_id)
                .bind(now)
                .fetch_one(conn)
                .await?;
            return Ok((old.id, replaced.filter(|blob| *blob != put.blob.hash)));
        }
        let draft = session.map(|_| (actor_id, now));
        sqlx::query(OVERWRITE)
            .bind(old.id)
            .bind(&put.blob.hash)
            .bind(put.blob.size)
            .bind(&mime)
            .bind(mtime)
            .bind(MAX_VERSIONS - 1)
            .bind(&put.checksum)
            .bind(actor_id)
            .bind(draft.map(|(user, _)| user))
            .bind(draft.map(|(_, at)| at))
            .execute(conn)
            .await?;
        Ok((old.id, None))
    }

    async fn continues_draft(
        &self,
        conn: &mut PgConnection,
        node_id: i64,
        actor_id: i64,
        session: Session,
        now: i64,
    ) -> Result<bool> {
        if session.is_checkpoint {
            return Ok(false);
        }
        let (by, at): (Option<i64>, Option<i64>) = sqlx::query_as(DRAFT_STATE)
            .bind(node_id)
            .fetch_one(conn)
            .await?;
        Ok(by == Some(actor_id) && at.is_some_and(|at| now - at <= session.window_seconds))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Session {
    pub is_checkpoint: bool,
    pub window_seconds: i64,
}
