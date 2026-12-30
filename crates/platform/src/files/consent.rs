use std::collections::HashMap;

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};

use crate::files::watch::CHOOSE;
use crate::files::{FileAccess, refused};
use acloud_base::only;
use acloud_base::secret::unix_now;
use acloud_core::capabilities::covering::files_open_from;
use acloud_core::iam::Iam;
use acloud_files::{Clash, Entry, Permissions, Which, create_folders, find};
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult, audit};

const DROP_UNUSED: &str = "DELETE FROM plugin_file_grants WHERE by_opening AND given_at < $1";
const UNUSED_AFTER_SECONDS: i64 = 90 * 24 * 3600;
const HOLDS_FILES: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_live_members m
    JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
    WHERE m.scope = $1 AND m.plugin_id = $2 AND g.capability = 'acloud:platform/files'
      AND g.resource = ''
      AND coalesce(m.manifest_json -> 'capabilities' -> 'scopes' ? 'acloud:platform/files', false))";
const GIVE: &str = "INSERT INTO plugin_file_grants
    (tenant, plugin_id, node_id, person_id, can_write, given_at, by_opening)
    VALUES ($1, $2, $3, $4, $5, $6, $7)
    ON CONFLICT (tenant, plugin_id, person_id, node_id) DO UPDATE SET
        can_write = excluded.can_write OR plugin_file_grants.can_write,
        given_at = excluded.given_at,
        by_opening = excluded.by_opening AND plugin_file_grants.by_opening
    RETURNING can_write, (xmax = 0) AS is_new";
const TAKE_BACK: &str = "DELETE FROM plugin_file_grants
    WHERE tenant = $1 AND plugin_id = $2 AND node_id = $3 AND person_id = $4";
const MINE: &str =
    "SELECT g.plugin_id, g.node_id, NULL::text AS name, n.is_dir, g.can_write, g.given_at
    FROM plugin_file_grants g JOIN nodes n ON n.id = g.node_id
    WHERE g.tenant = $1 AND g.person_id = $2 ORDER BY g.given_at DESC, g.node_id LIMIT 500";

fn details(node: i64, is_write: bool) -> Value {
    json!({ "node": node, "write": is_write })
}

pub(super) async fn record_gift(
    conn: &mut PgConnection,
    by: Giving<'_>,
    given: FileGrant,
    by_opening: bool,
) -> CapabilityResult<(FileGrant, bool)> {
    let (can_write, is_new): (bool, bool) = sqlx::query_as(GIVE)
        .bind(by.tenant)
        .bind(by.plugin)
        .bind(given.node)
        .bind(by.person)
        .bind(given.can_write)
        .bind(unix_now())
        .bind(by_opening)
        .fetch_one(&mut *conn)
        .await?;
    let given = FileGrant { can_write, ..given };
    let what = details(given.node, given.can_write);
    let action = "component.file.give";
    audit::record(conn, Some(by.person), action, by.plugin, what).await?;
    sqlx::query(CHOOSE)
        .bind(by.scope)
        .bind(by.tenant)
        .bind(by.plugin)
        .bind(given.node)
        .execute(&mut *conn)
        .await?;
    Ok((given, is_new))
}

pub(super) const fn may_be_given(entry: &Entry, by_opening: bool) -> bool {
    let is_folder_opened = by_opening && entry.node.is_dir;
    entry.node.parent_id.is_some() && entry.node.trashed_at.is_none() && !is_folder_opened
}

#[derive(Debug, Clone, Copy)]
pub struct Giving<'a> {
    pub scope: &'a str,
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub person: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileGrant {
    pub node: i64,
    pub can_write: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct GivenFile {
    pub plugin_id: String,
    pub node_id: i64,
    pub name: Option<String>,
    pub is_dir: bool,
    pub can_write: bool,
    pub given_at: i64,
}

#[derive(Clone)]
pub struct FileGifts {
    pub(super) access: FileAccess,
}

impl FileGifts {
    pub const fn new(db: PgPool, iam: Iam) -> Self {
        Self {
            access: FileAccess::new(db, iam),
        }
    }

    pub(super) async fn holds_files(&self, by: Giving<'_>) -> CapabilityResult<bool> {
        Ok(sqlx::query_scalar(HOLDS_FILES)
            .bind(by.scope)
            .bind(by.plugin)
            .fetch_one(&self.access.db)
            .await?)
    }

    pub async fn for_viewer(&self, by: Giving<'_>, node: i64) -> CapabilityResult<Entry> {
        if !self.holds_files(by).await? {
            return Err(CapabilityError::NotFound);
        }
        let holder = (by.tenant, by.plugin);
        let access = self.access.access_of(holder, Some(by.person), node).await?;
        Ok(access.entry)
    }

    pub async fn unopened(
        &self,
        by: Giving<'_>,
        zone: &str,
        node: i64,
    ) -> CapabilityResult<Option<Entry>> {
        let is_open = {
            let mut c = self.access.db.acquire().await?;
            files_open_from(&mut c, zone).await.map_err(refused)?
        };
        let holder = (by.tenant, by.plugin);
        match self.access.access_of(holder, Some(by.person), node).await {
            Err(CapabilityError::NotFound) => {}
            Err(error) => return Err(error),
            Ok(_) => return Ok(None),
        }
        let seen = self.access.seen(by.person, &[node]).await?;
        let found = seen.into_iter().find(|entry| may_be_given(entry, true));
        Ok(found.filter(|_| is_open))
    }

    pub async fn give_chosen(
        &self,
        by: Giving<'_>,
        wanted: FileGrant,
    ) -> CapabilityResult<Option<FileGrant>> {
        self.give(by, wanted, false).await
    }

    pub async fn give_opened(
        &self,
        by: Giving<'_>,
        wanted: FileGrant,
    ) -> CapabilityResult<Option<FileGrant>> {
        self.give(by, wanted, true).await
    }

    pub async fn give_new_folder(
        &self,
        by: Giving<'_>,
        name: &str,
        can_write: bool,
    ) -> CapabilityResult<Entry> {
        if !self.holds_files(by).await? {
            return Err(CapabilityError::Denied);
        }
        let (db, ctx) = self.access.as_person(by.person);
        let mut tx = db.begin();
        let c = tx.conn().await.map_err(refused)?;
        let home = find(c, &ctx, Which::Path(&[])).await.and_then(only);
        let home = home.map_err(refused)?.node.id;
        let paths = [vec![name.to_owned()]];
        let made = create_folders(&mut tx, &ctx, home, &paths, Clash::Rename).await;
        let folder = made.and_then(only).map_err(refused)?;
        let given = FileGrant {
            node: folder.node.id,
            can_write,
        };
        let c = tx.conn().await.map_err(refused)?;
        record_gift(c, by, given, false).await?;
        tx.commit().await.map_err(refused)?;
        Ok(folder)
    }

    async fn give(
        &self,
        by: Giving<'_>,
        wanted: FileGrant,
        by_opening: bool,
    ) -> CapabilityResult<Option<FileGrant>> {
        if !self.holds_files(by).await? {
            return Ok(None);
        }
        let (db, ctx) = self.access.as_person(by.person);
        let mut c = db.connection().await.map_err(refused)?;
        let found = find(&mut c, &ctx, Which::Ids(&[wanted.node])).await;
        drop(c);
        let entry = found.and_then(only).map_err(refused)?;
        if !may_be_given(&entry, by_opening) {
            return Err(CapabilityError::Denied);
        }
        let can_change = entry.permissions.allows(Permissions::UPDATE)
            || (entry.node.is_dir && entry.permissions.allows(Permissions::CREATE));
        let given = FileGrant {
            node: wanted.node,
            can_write: wanted.can_write && can_change,
        };
        let mut tx = self.access.db.begin().await?;
        let (given, _) = record_gift(&mut tx, by, given, by_opening).await?;
        tx.commit().await?;
        Ok(Some(given))
    }

    pub async fn take_back(&self, by: Giving<'_>, node: i64) -> CapabilityResult<()> {
        let mut tx = self.access.db.begin().await?;
        let removed = sqlx::query(TAKE_BACK)
            .bind(by.tenant)
            .bind(by.plugin)
            .bind(node)
            .bind(by.person)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if removed == 0 {
            return Err(CapabilityError::NotFound);
        }
        let what = details(node, false);
        let action = "component.file.take_back";
        audit::record(&mut tx, Some(by.person), action, by.plugin, what).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn given_by(&self, tenant: &str, person: i64) -> CapabilityResult<Vec<GivenFile>> {
        let mut given: Vec<GivenFile> = sqlx::query_as(MINE)
            .bind(tenant)
            .bind(person)
            .fetch_all(&self.access.db)
            .await?;
        let nodes: Vec<i64> = given.iter().map(|one| one.node_id).collect();
        let names: HashMap<i64, String> = self
            .access
            .seen(person, &nodes)
            .await?
            .into_iter()
            .map(|entry| (entry.node.id, entry.name))
            .collect();
        for one in &mut given {
            one.name = names.get(&one.node_id).cloned();
        }
        Ok(given)
    }

    pub(crate) async fn drop_unused(&self, now_seconds: i64) -> CapabilityResult<()> {
        sqlx::query(DROP_UNUSED)
            .bind(now_seconds - UNUSED_AFTER_SECONDS)
            .execute(&self.access.db)
            .await?;
        Ok(())
    }
}
