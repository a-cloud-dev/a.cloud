use std::collections::{HashMap, HashSet};

use acloud_files::names::with_suffix;
use sqlx::PgConnection;

use super::Entry;
use super::rows::{ChildRow, EntryRow};
use super::sql::MOUNTS;
use crate::Result;
use crate::secret::unix_now;

pub(crate) struct Mount {
    pub entry: Entry,
    pub sharer_username: String,
    pub own_names: Vec<String>,
}

pub(crate) async fn load_raw(conn: &mut PgConnection, user_id: i64) -> Result<Vec<Mount>> {
    let rows: Vec<ChildRow> = sqlx::query_as(MOUNTS.as_str())
        .bind(user_id)
        .bind(unix_now())
        .fetch_all(&mut *conn)
        .await?;

    Ok(rows.into_iter().map(mount_of).collect())
}

pub(crate) async fn load(conn: &mut PgConnection, user_id: i64) -> Result<Vec<Entry>> {
    Ok(named(load_raw(conn, user_id).await?, &HashSet::new()))
}

pub(crate) fn mount_of(row: ChildRow) -> Mount {
    Mount {
        sharer_username: row.sharer_username.unwrap_or_default(),
        own_names: row.clashes.unwrap_or_default(),
        entry: row.row.into_entry(),
    }
}

pub(crate) fn named(mut mounts: Vec<Mount>, own: &HashSet<String>) -> Vec<Entry> {
    let mut taken: HashSet<String> = own.clone();
    for mount in &mounts {
        taken.extend(mount.own_names.iter().cloned());
    }
    mounts.sort_by_key(|mount| mount.entry.node.id);
    let mut entries = Vec::with_capacity(mounts.len());
    for mount in mounts {
        let name = free_name(&mount.entry.node.name, &mount.sharer_username, &taken);
        taken.insert(name.clone());
        entries.push(Entry {
            name,
            ..mount.entry
        });
    }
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

pub(crate) async fn patch_names(
    conn: &mut PgConnection,
    user_id: i64,
    entries: Vec<Entry>,
) -> Result<Vec<Entry>> {
    if !entries.iter().any(|entry| entry.is_mount) {
        return Ok(entries);
    }
    let names: HashMap<i64, String> = load(conn, user_id)
        .await?
        .into_iter()
        .map(|mount| (mount.node.id, mount.name))
        .collect();
    Ok(entries
        .into_iter()
        .map(|entry| match names.get(&entry.node.id) {
            Some(name) if entry.is_mount => Entry {
                name: name.clone(),
                ..entry
            },
            _ => entry,
        })
        .collect())
}

pub(crate) async fn one(conn: &mut PgConnection, user_id: i64, row: EntryRow) -> Result<Entry> {
    let entries = patch_names(conn, user_id, vec![row.into_entry()]).await?;
    entries.into_iter().next().ok_or(crate::Error::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{Node, Permissions};

    fn mount(id: i64, name: &str, sharer: &str, own: &[&str]) -> Mount {
        Mount {
            sharer_username: sharer.to_owned(),
            own_names: own.iter().map(|name| (*name).to_owned()).collect(),
            entry: Entry {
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
                    modified_by: None,
                },
                name: name.to_owned(),
                permissions: Permissions::VIEWER,
                owner_username: String::new(),
                owner_name: String::new(),
                modified_by_name: None,
                modified_by_username: None,
                is_mount: true,
                is_starred: false,
                is_shared: true,
                has_preview: false,
                team_id: None,
            },
        }
    }

    #[test]
    fn colliding_mounts_get_the_sharer_then_a_number() {
        let entries = named(
            vec![
                mount(1, "docs", "ann", &["docs"]),
                mount(2, "docs", "ann", &[]),
                mount(3, "docs", "ann", &[]),
                mount(4, "docs", "bob", &[]),
            ],
            &HashSet::new(),
        );
        let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(
            names,
            ["docs (ann)", "docs (ann) 2", "docs (ann) 3", "docs (bob)"]
        );
    }
}
