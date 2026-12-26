use acloud_files::history::record;
use acloud_files::locks::Spot;
use std::collections::HashSet;

use sqlx::PgConnection;

use super::limits::require_subtree_depth;
use super::txn::bump;
use super::{Entry, Files, Permissions, read};
use crate::secret::unix_now;
use crate::{Error, Result, shares};
use acloud_files::names::restored_candidates;

const DESTINATION: &str = include_str!("../../sql/files/restore_destination.sql");

const TAKEN_NAMES: &str = include_str!("../../sql/files/taken_names.sql");

const RESTORE_NODE: &str = include_str!("../../sql/files/restore_node.sql");

const PURGE_TREE: &str = include_str!("../../sql/files/purge_tree.sql");

const TEAM_RIGHTS: &str = include_str!("../../sql/files/team_rights.sql");

const STAR: &str = include_str!("../../sql/files/star.sql");

async fn may_empty(conn: &mut PgConnection, user_id: i64, owner_id: i64) -> Result<bool> {
    if owner_id == user_id {
        return Ok(true);
    }
    let bits: Option<i32> = sqlx::query_scalar(TEAM_RIGHTS)
        .bind(user_id)
        .bind(unix_now())
        .bind(owner_id)
        .fetch_optional(conn)
        .await?;
    Ok(bits.is_some_and(|bits| bits & Permissions::DELETE.bits() != 0))
}

impl Files {
    pub async fn set_starred(&self, user_id: i64, node_id: i64, is_starred: bool) -> Result<()> {
        if is_starred {
            let found: i64 = sqlx::query_scalar(STAR)
                .bind(user_id)
                .bind(node_id)
                .bind(unix_now())
                .fetch_one(&self.db)
                .await?;
            return if found == 0 {
                Err(Error::NotFound)
            } else {
                Ok(())
            };
        }
        sqlx::query("DELETE FROM stars WHERE user_id = $1 AND node_id = $2")
            .bind(user_id)
            .bind(node_id)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn trash(&self, user_id: i64, node_id: i64) -> Result<()> {
        let mut locked = self.begin_locked(user_id, &[node_id]).await?;
        let held = locked.get(node_id)?.clone();
        held.require(Permissions::READ)?;
        if held.node.trashed_at.is_some() || !held.is_reachable && held.node.owner_id != user_id {
            return Err(Error::NotFound);
        }
        let Some(parent_id) = held.node.parent_id else {
            return Err(Error::Forbidden);
        };
        if held.is_mount {
            shares::leave_in(&mut locked.tx, user_id, node_id).await?;
        } else {
            held.require(Permissions::DELETE)?;
            self.require_unlocked(&mut locked, user_id, &[Spot::Tree(node_id)])
                .await?;
            super::relocate::trash_existing(&mut locked.tx, &held.node, unix_now()).await?;
            bump(&mut locked.tx, parent_id, 0).await?;
            record(&mut locked.tx, node_id, user_id, "trashed", None).await?;
        }
        locked.tx.commit().await?;
        Ok(())
    }

    pub async fn restore(&self, user_id: i64, node_id: i64) -> Result<Entry> {
        let mut locked = self.begin_locked(user_id, &[node_id]).await?;
        let node = locked.get(node_id)?.node.clone();
        if node.trashed_at.is_none() || !may_empty(&mut locked.tx, user_id, node.owner_id).await? {
            return Err(Error::NotFound);
        }
        let destination: i64 = sqlx::query_scalar(DESTINATION)
            .bind(node.parent_id)
            .bind(node.owner_id)
            .fetch_one(&mut *locked.tx)
            .await?;
        if node.is_dir {
            require_subtree_depth(&mut locked.tx, destination, node_id).await?;
        }
        let candidates = restored_candidates(&node.name);
        let taken: HashSet<String> = sqlx::query_scalar(TAKEN_NAMES)
            .bind(destination)
            .bind(&candidates)
            .fetch_all(&mut *locked.tx)
            .await?
            .into_iter()
            .collect();
        let name = candidates
            .into_iter()
            .find(|candidate| !taken.contains(candidate))
            .ok_or_else(|| Error::AlreadyExists(node.name.clone()))?;
        sqlx::query(RESTORE_NODE)
            .bind(node_id)
            .bind(destination)
            .bind(&name)
            .bind(user_id)
            .execute(&mut *locked.tx)
            .await?;
        bump(&mut locked.tx, destination, node.size).await?;
        record(&mut locked.tx, node_id, user_id, "restored", None).await?;
        let entry = read::find(&mut locked.tx, user_id, node_id).await?;
        locked.tx.commit().await?;
        Ok(entry)
    }

    pub async fn purge(&self, user_id: i64, node_id: i64) -> Result<()> {
        let mut locked = self.begin_locked(user_id, &[node_id]).await?;
        let node = locked.get(node_id)?.node.clone();
        if !may_empty(&mut locked.tx, user_id, node.owner_id).await? {
            return Err(Error::NotFound);
        }
        if node.trashed_at.is_none() {
            return Err(Error::Forbidden);
        }
        sqlx::query(PURGE_TREE)
            .bind(node_id)
            .execute(&mut *locked.tx)
            .await?;
        locked.tx.commit().await?;
        Ok(())
    }

    pub async fn empty_trash(&self, user_id: i64) -> Result<()> {
        let mut locked = self.begin_owner(user_id).await?;
        sqlx::query("DELETE FROM nodes WHERE owner_id = $1 AND trashed_at IS NOT NULL")
            .bind(user_id)
            .execute(&mut *locked.tx)
            .await?;
        locked.tx.commit().await?;
        Ok(())
    }
}
