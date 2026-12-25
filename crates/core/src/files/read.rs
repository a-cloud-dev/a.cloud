use std::collections::HashSet;

use sqlx::PgConnection;

use super::Picking;
use super::rows::{ChildRow, EntryRow};
use super::{Crumb, Entry, Node, Usage, mounts, sql};
use crate::secret::unix_now;
use crate::{Error, Result};

const MAX_LIMIT: i64 = 1000;
const SEARCH_CANDIDATES: i64 = 2000;

#[derive(sqlx::FromRow)]
struct CrumbRow {
    id: i64,
    name: String,
    is_shared_with_me: bool,
}

#[derive(sqlx::FromRow)]
struct LimitRow {
    bits: i32,
    used: i64,
    trashed: i64,
    quota: Option<i64>,
}

pub(crate) async fn root(conn: &mut PgConnection, user_id: i64) -> Result<Entry> {
    let row: EntryRow = sqlx::query_as(sql::ROOT.as_str())
        .bind(user_id)
        .fetch_one(&mut *conn)
        .await?;
    with_root_etag(conn, user_id, row.into_entry()).await
}

pub(crate) async fn with_root_etag(
    conn: &mut PgConnection,
    user_id: i64,
    entry: Entry,
) -> Result<Entry> {
    if entry.node.parent_id.is_some() || entry.node.owner_id != user_id {
        return Ok(entry);
    }
    let mounted: Option<String> = sqlx::query_scalar(sql::MOUNT_STATE.as_str())
        .bind(user_id)
        .bind(unix_now())
        .fetch_one(conn)
        .await?;
    Ok(match mounted {
        None => entry,
        Some(state) => {
            let digest = blake3::hash(format!("{}|{state}", entry.node.etag).as_bytes()).to_hex();
            let node = Node {
                etag: digest[..32].to_owned(),
                ..entry.node
            };
            Entry { node, ..entry }
        }
    })
}

pub(crate) async fn find(conn: &mut PgConnection, user_id: i64, node_id: i64) -> Result<Entry> {
    let found = find_each(conn, user_id, &[node_id]).await?;
    found.into_iter().next().ok_or(Error::NotFound)
}

pub(crate) async fn find_each(
    conn: &mut PgConnection,
    user_id: i64,
    node_ids: &[i64],
) -> Result<Vec<Entry>> {
    let rows: Vec<EntryRow> = sqlx::query_as(sql::FIND.as_str())
        .bind(user_id)
        .bind(unix_now())
        .bind(node_ids)
        .fetch_all(&mut *conn)
        .await?;
    let seen = rows
        .into_iter()
        .filter(|row| row.permissions != 0)
        .collect();
    let mut found = Vec::new();
    for entry in entries_of(conn, user_id, seen).await? {
        found.push(with_root_etag(conn, user_id, entry).await?);
    }
    Ok(found)
}

pub(crate) async fn children_page(
    conn: &mut PgConnection,
    user_id: i64,
    node_id: i64,
    (after, limit): (&str, i64),
) -> Result<Vec<Entry>> {
    let rows: Vec<EntryRow> = sqlx::query_as(sql::CHILDREN_PAGE.as_str())
        .bind(user_id)
        .bind(unix_now())
        .bind(node_id)
        .bind(after)
        .bind(limit)
        .fetch_all(conn)
        .await?;
    Ok(rows.into_iter().map(EntryRow::into_entry).collect())
}

pub(crate) async fn children(
    conn: &mut PgConnection,
    user_id: i64,
    node_id: i64,
) -> Result<Vec<Entry>> {
    let rows: Vec<ChildRow> = sqlx::query_as(sql::CHILDREN.as_str())
        .bind(user_id)
        .bind(unix_now())
        .bind(node_id)
        .fetch_all(&mut *conn)
        .await?;
    if rows.is_empty() {
        find(conn, user_id, node_id).await?;
        return Ok(Vec::new());
    }
    let (mounted, own): (Vec<ChildRow>, Vec<ChildRow>) =
        rows.into_iter().partition(ChildRow::is_mount);
    let own_names: HashSet<String> = own.iter().map(|row| row.row.entry_name.clone()).collect();
    let mut entries: Vec<Entry> = own.into_iter().map(|row| row.row.into_entry()).collect();
    entries.extend(mounts::named(
        mounted.into_iter().map(mounts::mount_of).collect(),
        &own_names,
    ));
    entries.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(entries)
}

pub(crate) async fn crumbs(
    conn: &mut PgConnection,
    user_id: i64,
    node_id: i64,
) -> Result<Vec<Crumb>> {
    let entry = find(conn, user_id, node_id).await?;

    crumbs_of(conn, user_id, &entry).await
}

pub(crate) async fn crumbs_of(
    conn: &mut PgConnection,
    user_id: i64,
    entry: &Entry,
) -> Result<Vec<Crumb>> {
    let node_id = entry.node.id;
    let rows: Vec<CrumbRow> = sqlx::query_as(sql::ANCESTORS.as_str())
        .bind(user_id)
        .bind(unix_now())
        .bind(node_id)
        .fetch_all(&mut *conn)
        .await?;
    let mut upward: Vec<Crumb> = Vec::with_capacity(rows.len() + 1);
    for row in rows {
        let is_mount = entry.node.owner_id != user_id && row.is_shared_with_me;
        upward.push(Crumb {
            id: row.id,
            name: row.name,
        });
        if is_mount {
            return mount_crumbs(conn, user_id, upward).await;
        }
    }
    upward.reverse();
    Ok(upward)
}

async fn mount_crumbs(
    conn: &mut PgConnection,
    user_id: i64,
    mut upward: Vec<Crumb>,
) -> Result<Vec<Crumb>> {
    let mount_id = upward.last().map(|crumb| crumb.id).ok_or(Error::NotFound)?;
    let mounted = mounts::load(conn, user_id).await?;
    let name = mounted
        .into_iter()
        .find(|entry| entry.node.id == mount_id)
        .map(|entry| entry.name)
        .ok_or(Error::NotFound)?;
    if let Some(last) = upward.last_mut() {
        last.name = name;
    }
    let own_root = root(conn, user_id).await?;
    upward.push(Crumb {
        id: own_root.node.id,
        name: String::new(),
    });
    upward.reverse();
    Ok(upward)
}

pub(crate) async fn limits(
    conn: &mut PgConnection,
    user_id: i64,
    parent_id: i64,
) -> Result<Option<i64>> {
    let row: LimitRow = sqlx::query_as(sql::UPLOAD_LIMIT.as_str())
        .bind(user_id)
        .bind(unix_now())
        .bind(parent_id)
        .fetch_one(conn)
        .await?;
    if row.bits == 0 {
        return Err(Error::NotFound);
    }
    Ok(row
        .quota
        .map(|quota| (quota - row.used - row.trashed).max(0)))
}

pub(crate) async fn usage(conn: &mut PgConnection, user_id: i64) -> Result<Usage> {
    let (used, trashed, versions, quota): (i64, i64, i64, Option<i64>) =
        sqlx::query_as(sql::USAGE.as_str())
            .bind(user_id)
            .fetch_one(conn)
            .await?;
    Ok(Usage {
        used,
        trashed,
        versions,
        quota,
    })
}

async fn entries_of(
    conn: &mut PgConnection,
    user_id: i64,
    rows: Vec<EntryRow>,
) -> Result<Vec<Entry>> {
    let entries = rows.into_iter().map(EntryRow::into_entry).collect();
    mounts::patch_names(conn, user_id, entries).await
}

pub(crate) async fn recent(
    conn: &mut PgConnection,
    user_id: i64,
    limit: i64,
) -> Result<Vec<Entry>> {
    let rows = sqlx::query_as(sql::RECENT.as_str())
        .bind(user_id)
        .bind(limit.clamp(0, MAX_LIMIT))
        .fetch_all(&mut *conn)
        .await?;
    entries_of(conn, user_id, rows).await
}

pub(crate) async fn starred(conn: &mut PgConnection, user_id: i64) -> Result<Vec<Entry>> {
    let rows = sqlx::query_as(sql::STARRED.as_str())
        .bind(user_id)
        .bind(unix_now())
        .fetch_all(&mut *conn)
        .await?;
    entries_of(conn, user_id, rows).await
}

pub(crate) async fn trashed(conn: &mut PgConnection, user_id: i64) -> Result<Vec<Entry>> {
    let own: Vec<EntryRow> = sqlx::query_as(sql::TRASHED.as_str())
        .bind(user_id)
        .fetch_all(&mut *conn)
        .await?;
    let teams: Vec<EntryRow> = sqlx::query_as(sql::TEAM_TRASHED.as_str())
        .bind(user_id)
        .bind(unix_now())
        .fetch_all(conn)
        .await?;
    let mut entries: Vec<Entry> = own.into_iter().map(EntryRow::into_entry).collect();
    entries.extend(teams.into_iter().map(EntryRow::into_entry));
    entries.sort_by(|left, right| {
        right
            .node
            .trashed_at
            .cmp(&left.node.trashed_at)
            .then(right.node.id.cmp(&left.node.id))
    });
    Ok(entries)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaceFilter {
    #[default]
    Any,
    Root,
    Shared,
    Folder(i64),
}

impl PlaceFilter {
    const fn parts(self) -> (&'static str, i64) {
        match self {
            Self::Any => ("any", 0),
            Self::Root => ("root", 0),
            Self::Shared => ("shared", 0),
            Self::Folder(id) => ("folder", id),
        }
    }
}

pub(crate) async fn search(
    conn: &mut PgConnection,
    user_id: i64,
    query: &str,
    limit: i64,
    place: PlaceFilter,
    picking: &Picking,
) -> Result<Vec<Entry>> {
    let rows = sqlx::query_as(sql::SEARCH.as_str())
        .bind(user_id)
        .bind(unix_now())
        .bind(like_pattern(&super::names::normalize(query.trim())))
        .bind(limit.clamp(0, MAX_LIMIT))
        .bind(SEARCH_CANDIDATES)
        .bind(place.parts().0)
        .bind(place.parts().1)
        .bind(picking.parts().0)
        .bind(picking.parts().1)
        .persistent(false)
        .fetch_all(&mut *conn)
        .await?;
    entries_of(conn, user_id, rows).await
}

fn like_pattern(query: &str) -> String {
    let mut pattern = String::with_capacity(query.len() + 2);
    pattern.push('%');
    for character in query.chars() {
        if matches!(character, '\\' | '%' | '_') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern.push('%');
    pattern
}

#[cfg(test)]
mod tests {
    use super::like_pattern;

    #[test]
    fn like_pattern_escapes_wildcards() {
        assert_eq!(like_pattern("50%_off\\"), "%50\\%\\_off\\\\%");
    }
}
