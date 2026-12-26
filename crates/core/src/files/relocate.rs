use std::collections::HashSet;

use acloud_files::history::record;
use acloud_files::locks::Spot;
use acloud_files::properties::MAX_BYTES_PER_PERSON;
use sqlx::PgConnection;

use super::limits::{
    MAX_COPY_NODES, depth_of, require_node_room, require_subtree_depth, tree_size,
};
use super::txn::{Held, Locked, bump};
use super::write::{EXISTING, check_quota, mime_for, require_live_dir};
use super::{Files, Node, Permissions, Target, Written, read};
use crate::secret::unix_now;
use crate::{Error, Result};
use acloud_files::names::validate_name;

const IS_WITHIN: &str = include_str!("../../sql/files/is_within.sql");

const INSIDE_CHOSEN: &str = include_str!("../../sql/files/inside_chosen.sql");

const TRASH_NODE: &str = include_str!("../../sql/files/trash_node.sql");

const CHANGE_OWNER: &str = include_str!("../../sql/files/change_owner.sql");

const TRANSFER_COUNTS: &str = include_str!("../../sql/files/transfer_counts.sql");

const MOVE_NODE: &str = include_str!("../../sql/files/move_node.sql");

const COPY_TREE: &str = include_str!("../../sql/files/copy_tree.sql");

pub(crate) async fn is_within(
    conn: &mut PgConnection,
    node_id: i64,
    ancestor_id: i64,
) -> Result<bool> {
    Ok(sqlx::query_scalar(IS_WITHIN)
        .bind(node_id)
        .bind(ancestor_id)
        .fetch_one(conn)
        .await?)
}

pub(crate) async fn trash_existing(
    conn: &mut PgConnection,
    existing: &Node,
    now: i64,
) -> Result<()> {
    sqlx::query(TRASH_NODE)
        .bind(existing.id)
        .bind(now)
        .execute(&mut *conn)
        .await?;
    if let Some(parent_id) = existing.parent_id {
        bump(conn, parent_id, -existing.size).await?;
    }
    Ok(())
}

struct Prepared {
    source: Held,
    parent: Held,
    existing: Option<Node>,
}

async fn prepare(locked: &mut Locked, node_id: i64, target: &Target) -> Result<Prepared> {
    let source = locked.get(node_id)?.clone();
    source.require(Permissions::READ)?;
    if source.node.trashed_at.is_some() || !source.is_reachable {
        return Err(Error::NotFound);
    }
    if source.node.parent_id.is_none() {
        return Err(Error::Forbidden);
    }
    let parent = locked.get(target.parent_id)?.clone();
    parent.require(Permissions::READ)?;
    require_live_dir(&parent)?;
    if is_within(&mut locked.tx, target.parent_id, node_id).await? {
        return Err(Error::invalid("target", "a folder cannot go into itself"));
    }
    let existing: Option<Node> = sqlx::query_as(EXISTING.as_str())
        .bind(target.parent_id)
        .bind(&target.name)
        .fetch_optional(&mut *locked.tx)
        .await?;
    Ok(Prepared {
        source,
        parent,
        existing,
    })
}

fn spots_of(source: Option<Spot>, prepared: &Prepared, target: &Target) -> Vec<Spot> {
    let mut spots: Vec<Spot> = source.into_iter().collect();
    spots.push(Spot::NewIn(target.parent_id));
    if let Some(existing) = prepared.existing.as_ref().filter(|_| target.is_overwrite) {
        spots.push(Spot::Tree(existing.id));
    }
    spots
}

async fn clear_target(locked: &mut Locked, prepared: &Prepared, target: &Target) -> Result<()> {
    let Some(existing) = &prepared.existing else {
        return Ok(());
    };
    if !target.is_overwrite {
        return Err(Error::AlreadyExists(target.name.clone()));
    }
    prepared.parent.require(Permissions::DELETE)?;
    if is_within(&mut locked.tx, prepared.source.node.id, existing.id).await? {
        return Err(Error::invalid("target", "the target contains the source"));
    }
    trash_existing(&mut locked.tx, existing, unix_now()).await
}

async fn check_move_limits(
    locked: &mut Locked,
    prepared: &Prepared,
    target: &Target,
) -> Result<()> {
    let source = &prepared.source.node;
    let new_owner = prepared.parent.node.owner_id;
    if source.is_dir && source.parent_id != Some(target.parent_id) {
        let old_depth = depth_of(&mut locked.tx, source.id).await?;
        let new_depth = depth_of(&mut locked.tx, target.parent_id).await? + 1;
        if new_depth > old_depth {
            require_subtree_depth(&mut locked.tx, target.parent_id, source.id).await?;
        }
    }
    if source.owner_id != new_owner {
        check_quota(&mut locked.tx, new_owner, source.size).await?;
        let moved = tree_size(&mut locked.tx, source.id, i64::MAX / 2).await?;
        require_node_room(&mut locked.tx, new_owner, moved).await?;
    }
    Ok(())
}

impl Files {
    pub async fn inside_chosen(&self, chosen: &[i64]) -> Result<HashSet<i64>> {
        let inside: Vec<i64> = sqlx::query_scalar(INSIDE_CHOSEN)
            .bind(chosen)
            .fetch_all(&self.db)
            .await?;
        Ok(inside.into_iter().collect())
    }

    pub async fn relocate(&self, user_id: i64, node_id: i64, target: Target) -> Result<Written> {
        let target = Target {
            name: validate_name(&target.name)?,
            ..target
        };
        let mut locked = self
            .begin_locked(user_id, &[node_id, target.parent_id])
            .await?;
        let prepared = prepare(&mut locked, node_id, &target).await?;
        if prepared.source.is_mount {
            return Err(Error::Forbidden);
        }
        let spots = spots_of(Some(Spot::Tree(node_id)), &prepared, &target);
        self.require_unlocked(&mut locked, user_id, &spots).await?;
        let source = &prepared.source.node;
        let is_rename = source.parent_id == Some(target.parent_id);
        if is_rename && source.name == target.name {
            return Ok(Written {
                entry: read::find(&mut locked.tx, user_id, node_id).await?,
                is_created: false,
            });
        }
        if is_rename {
            prepared.source.require(Permissions::UPDATE)?;
        } else {
            prepared.source.require(Permissions::DELETE)?;
            prepared.parent.require(Permissions::CREATE)?;
        }
        check_move_limits(&mut locked, &prepared, &target).await?;
        clear_target(&mut locked, &prepared, &target).await?;
        apply_move(&mut locked.tx, &prepared, &target, user_id).await?;
        let kind = if is_rename { "renamed" } else { "moved" };
        record(&mut locked.tx, node_id, user_id, kind, Some(&target.name)).await?;
        let entry = read::find(&mut locked.tx, user_id, node_id).await?;
        locked.tx.commit().await?;
        Ok(Written {
            entry,
            is_created: prepared.existing.is_none(),
        })
    }

    pub async fn copy(&self, user_id: i64, node_id: i64, target: Target) -> Result<Written> {
        let target = Target {
            name: validate_name(&target.name)?,
            ..target
        };
        let mut locked = self
            .begin_locked(user_id, &[node_id, target.parent_id])
            .await?;
        let prepared = prepare(&mut locked, node_id, &target).await?;
        prepared.parent.require(Permissions::CREATE)?;
        if prepared
            .existing
            .as_ref()
            .is_some_and(|existing| existing.id == node_id)
        {
            return Err(Error::invalid(
                "target",
                "the source and the target are the same",
            ));
        }
        let owner_id = prepared.parent.node.owner_id;
        let count = tree_size(&mut locked.tx, node_id, MAX_COPY_NODES).await?;
        if count > MAX_COPY_NODES {
            return Err(Error::invalid("source", "too many items to copy at once"));
        }
        require_node_room(&mut locked.tx, owner_id, count).await?;
        if prepared.source.node.is_dir {
            require_subtree_depth(&mut locked.tx, target.parent_id, node_id).await?;
        }
        let size = prepared.source.node.size;
        check_quota(&mut locked.tx, owner_id, size).await?;
        let spots = spots_of(None, &prepared, &target);
        self.require_unlocked(&mut locked, user_id, &spots).await?;
        clear_target(&mut locked, &prepared, &target).await?;
        let new_id: i64 = sqlx::query_scalar(COPY_TREE)
            .bind(node_id)
            .bind(owner_id)
            .bind(target.parent_id)
            .bind(&target.name)
            .bind(mime_for(&target.name))
            .bind(unix_now())
            .bind(user_id)
            .bind(MAX_BYTES_PER_PERSON)
            .fetch_one(&mut *locked.tx)
            .await?;
        bump(&mut locked.tx, target.parent_id, size).await?;
        record(&mut locked.tx, new_id, user_id, "created", None).await?;
        let entry = read::find(&mut locked.tx, user_id, new_id).await?;
        locked.tx.commit().await?;
        Ok(Written {
            entry,
            is_created: prepared.existing.is_none(),
        })
    }
}

async fn apply_move(
    conn: &mut PgConnection,
    prepared: &Prepared,
    target: &Target,
    actor_id: i64,
) -> Result<()> {
    let source = &prepared.source.node;
    let new_owner = prepared.parent.node.owner_id;
    if source.owner_id != new_owner {
        let (nodes, version_bytes, _): (i64, i64, i64) = sqlx::query_as(CHANGE_OWNER)
            .bind(source.id)
            .bind(new_owner)
            .bind(source.owner_id)
            .fetch_one(&mut *conn)
            .await?;
        sqlx::query(TRANSFER_COUNTS)
            .bind(new_owner)
            .bind(source.owner_id)
            .bind(nodes)
            .bind(version_bytes)
            .execute(&mut *conn)
            .await?;
    }
    let mime = if source.is_dir {
        source.mime.clone()
    } else {
        mime_for(&target.name)
    };
    sqlx::query(MOVE_NODE)
        .bind(source.id)
        .bind(target.parent_id)
        .bind(&target.name)
        .bind(mime)
        .bind(actor_id)
        .execute(&mut *conn)
        .await?;
    match source.parent_id {
        Some(old_parent) if old_parent == target.parent_id => bump(conn, old_parent, 0).await,
        Some(old_parent) => {
            bump(conn, old_parent, -source.size).await?;
            bump(conn, target.parent_id, source.size).await
        }
        None => Ok(()),
    }
}
