use std::collections::HashMap;

use acloud_base::secret::unix_now;
use acloud_base::{Actor, Ctx, Result};
use sqlx::PgConnection;

use super::rows::{EntryRow, mounts, with_mount_names};
use crate::names::normalize_all;
use crate::seen::lensed;
use crate::sql::query;
use crate::{Entry, Node};

query!(FIND, "listing/find.sql");
query!(WALK_FROM_ROOT, "listing/walk_from_root.sql");
query!(WALK_FROM_NODE, "listing/walk_from_node.sql");
query!(MOUNT_STATE, "listing/mount_state.sql");
query!(LINK_FIND, "listing/link_find.sql");
query!(LINK_WALK, "listing/link_walk.sql");

const ETAG_LENGTH: usize = 32;

#[derive(Clone, Copy, Debug)]
pub enum Which<'a> {
    Ids(&'a [i64]),
    Path(&'a [String]),
}

pub async fn find(c: &mut PgConnection, ctx: &Ctx<'_>, which: Which<'_>) -> Result<Vec<Entry>> {
    let found = match (ctx.actor, which) {
        (Actor::Link(link), Which::Ids(ids)) => in_order(ids, link_rows(c, link, ids).await?),
        (Actor::Link(link), Which::Path(path)) => below_link(c, link, &normalize_all(path)).await?,
        (_, Which::Ids(ids)) => by_ids(c, ctx.require_person()?, ids).await?,
        (_, Which::Path(path)) => at_path(c, ctx.require_person()?, &normalize_all(path))
            .await?
            .into_iter()
            .collect(),
    };
    lensed(c, ctx, found).await
}

fn in_order(ids: &[i64], found: Vec<Entry>) -> Vec<Entry> {
    let mut by_id: HashMap<i64, Entry> = found
        .into_iter()
        .map(|entry| (entry.node.id, entry))
        .collect();
    ids.iter().filter_map(|id| by_id.remove(id)).collect()
}

async fn by_ids(c: &mut PgConnection, me: i64, ids: &[i64]) -> Result<Vec<Entry>> {
    let rows: Vec<EntryRow> = sqlx::query_as(FIND.as_str())
        .bind(me)
        .bind(unix_now())
        .bind(ids)
        .fetch_all(&mut *c)
        .await?;
    let held = rows
        .into_iter()
        .filter(|row| row.permissions != 0)
        .collect();
    let mut found = in_order(ids, with_mount_names(c, me, held).await?);
    if let Some(home) = found.iter_mut().find(|entry| is_home(entry, me)) {
        home.node.etag = home_etag(c, me, &home.node).await?;
    }
    Ok(found)
}

async fn at_path(c: &mut PgConnection, me: i64, path: &[String]) -> Result<Option<Entry>> {
    let own: Option<EntryRow> = sqlx::query_as(WALK_FROM_ROOT.as_str())
        .bind(me)
        .bind(path)
        .fetch_optional(&mut *c)
        .await?;
    if let Some(row) = own {
        let mut entry = Entry::from(row);
        if is_home(&entry, me) {
            entry.node.etag = home_etag(c, me, &entry.node).await?;
        }
        return Ok(Some(entry));
    }
    let Some((first, rest)) = path.split_first() else {
        return Ok(None);
    };
    let mounted = mounts(c, me).await?;
    let mount = mounted.into_iter().find(|entry| &entry.name == first);
    match mount {
        Some(mount) if !rest.is_empty() => below_mount(c, me, mount.node.id, rest).await,
        found => Ok(found),
    }
}

async fn below_mount(
    c: &mut PgConnection,
    me: i64,
    mount: i64,
    rest: &[String],
) -> Result<Option<Entry>> {
    let row: Option<EntryRow> = sqlx::query_as(WALK_FROM_NODE.as_str())
        .bind(me)
        .bind(unix_now())
        .bind(mount)
        .bind(rest)
        .fetch_optional(c)
        .await?;
    Ok(row.filter(|row| row.permissions != 0).map(Entry::from))
}

fn is_home(entry: &Entry, me: i64) -> bool {
    entry.node.parent_id.is_none() && entry.node.owner_id == me
}

async fn home_etag(c: &mut PgConnection, me: i64, home: &Node) -> Result<String> {
    let mounted: Option<String> = sqlx::query_scalar(MOUNT_STATE.as_str())
        .bind(me)
        .bind(unix_now())
        .fetch_one(c)
        .await?;
    Ok(match mounted {
        None => home.etag.clone(),
        Some(state) => blake3::hash(format!("{}|{state}", home.etag).as_bytes())
            .to_hex()
            .chars()
            .take(ETAG_LENGTH)
            .collect(),
    })
}

pub(super) async fn link_rows(c: &mut PgConnection, link: i64, ids: &[i64]) -> Result<Vec<Entry>> {
    let rows: Vec<EntryRow> = sqlx::query_as(LINK_FIND.as_str())
        .bind(link)
        .bind(unix_now())
        .bind(ids)
        .fetch_all(c)
        .await?;
    Ok(rows.into_iter().map(Entry::from).collect())
}

async fn below_link(c: &mut PgConnection, link: i64, path: &[String]) -> Result<Vec<Entry>> {
    let rows: Vec<EntryRow> = sqlx::query_as(LINK_WALK.as_str())
        .bind(link)
        .bind(unix_now())
        .bind(path)
        .fetch_all(c)
        .await?;
    Ok(rows.into_iter().map(Entry::from).collect())
}
