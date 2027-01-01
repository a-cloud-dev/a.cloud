use std::collections::{HashMap, HashSet};

use acloud_base::Result;
use acloud_base::secret::unix_now;
use sqlx::PgConnection;

use crate::names::with_suffix;
use crate::sql::query;
use crate::{Entry, Node, Permissions, Person};

query!(MOUNTS, "listing/mounts.sql");

#[derive(sqlx::FromRow)]
pub(super) struct EntryRow {
    #[sqlx(flatten)]
    node: Node,
    pub permissions: i32,
    shown_owner_id: i64,
    owner_username: String,
    owner_name: String,
    modified_by: Option<i64>,
    modified_by_username: Option<String>,
    modified_by_name: Option<String>,
    pub is_mount: bool,
    is_starred: bool,
    is_shared: bool,
    has_preview: bool,
    team_id: Option<i64>,
}

#[derive(sqlx::FromRow)]
pub(super) struct ChildRow {
    #[sqlx(flatten)]
    pub row: EntryRow,
    sharer_username: Option<String>,
    clashes: Option<Vec<String>>,
}

impl From<EntryRow> for Entry {
    fn from(row: EntryRow) -> Self {
        let changer = row.modified_by.zip(row.modified_by_username);
        Self {
            name: row.node.name.clone(),
            permissions: Permissions::from_bits(row.permissions),
            owner: Person {
                id: row.shown_owner_id,
                username: row.owner_username,
                name: row.owner_name,
            },
            modified_by: changer
                .zip(row.modified_by_name)
                .map(|((id, username), name)| Person { id, username, name }),
            is_mount: row.is_mount,
            is_starred: row.is_starred,
            is_shared: row.is_shared,
            has_preview: row.has_preview,
            team_id: row.team_id,
            node: row.node,
        }
    }
}

pub(super) async fn mounts(c: &mut PgConnection, me: i64) -> Result<Vec<Entry>> {
    let rows = sqlx::query_as(MOUNTS.as_str())
        .bind(me)
        .bind(unix_now())
        .fetch_all(c)
        .await?;
    Ok(named(rows))
}

pub(super) async fn with_mount_names(
    c: &mut PgConnection,
    me: i64,
    rows: Vec<EntryRow>,
) -> Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = rows.into_iter().map(Entry::from).collect();
    if !entries.iter().any(|entry| entry.is_mount) {
        return Ok(entries);
    }
    let mut names: HashMap<i64, String> = mounts(c, me)
        .await?
        .into_iter()
        .map(|mount| (mount.node.id, mount.name))
        .collect();
    for entry in entries.iter_mut().filter(|entry| entry.is_mount) {
        if let Some(name) = names.remove(&entry.node.id) {
            entry.name = name;
        }
    }
    Ok(entries)
}

pub(super) fn named(mut mounts: Vec<ChildRow>) -> Vec<Entry> {
    let mut taken: HashSet<String> = mounts
        .iter_mut()
        .flat_map(|mount| mount.clashes.take().unwrap_or_default())
        .collect();
    mounts.sort_by_key(|mount| mount.row.node.id);
    let mut entries: Vec<Entry> = mounts
        .into_iter()
        .map(|mount| {
            let sharer = mount.sharer_username.unwrap_or_default();
            let name = free_name(&mount.row.node.name, &sharer, &taken);
            taken.insert(name.clone());
            Entry {
                name,
                ..mount.row.into()
            }
        })
        .collect();
    entries.sort_by(|left, right| left.name.cmp(&right.name));
    entries
}

fn free_name(base: &str, sharer: &str, taken: &HashSet<String>) -> String {
    if !taken.contains(base) {
        return base.to_owned();
    }
    let with_sharer = with_suffix(base, &format!(" ({sharer})"));
    if !taken.contains(&with_sharer) {
        return with_sharer;
    }
    (2_u64..)
        .map(|number| with_suffix(&with_sharer, &format!(" {number}")))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or(with_sharer)
}

#[cfg(test)]
mod tests {
    use super::{ChildRow, EntryRow, named};
    use crate::Node;

    fn mount(id: i64, name: &str, sharer: &str, own: &[&str]) -> ChildRow {
        ChildRow {
            row: EntryRow {
                node: Node {
                    id,
                    owner_id: 1,
                    parent_id: Some(1),
                    name: name.to_owned(),
                    is_dir: true,
                    size: 0,
                    mime: String::new(),
                    blob: None,
                    etag: String::new(),
                    mtime: 0,
                    created_at: 0,
                    trashed_at: None,
                    checksum: None,
                },
                permissions: 1,
                shown_owner_id: 1,
                owner_username: String::new(),
                owner_name: String::new(),
                modified_by: None,
                modified_by_username: None,
                modified_by_name: None,
                is_mount: true,
                is_starred: false,
                is_shared: true,
                has_preview: false,
                team_id: None,
            },
            sharer_username: Some(sharer.to_owned()),
            clashes: Some(own.iter().map(|name| (*name).to_owned()).collect()),
        }
    }

    #[test]
    fn colliding_mounts_get_the_sharer_then_a_number() {
        let entries = named(vec![
            mount(1, "docs", "ann", &["docs"]),
            mount(2, "docs", "ann", &[]),
            mount(3, "docs", "ann", &[]),
            mount(4, "docs", "bob", &[]),
        ]);
        let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(
            names,
            ["docs (ann)", "docs (ann) 2", "docs (ann) 3", "docs (bob)"]
        );
    }
}
