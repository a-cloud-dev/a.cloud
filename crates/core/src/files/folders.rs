use super::limits::{require_depth, require_node_room};
use super::transfer::free_name;
use super::txn::{Locked, bump};
use super::write::require_live_dir;
use super::{Entry, Files, Permissions, read};
use crate::secret::unix_now;
use crate::{Error, Result};
use acloud_files::history::record;
use acloud_files::locks::Spot;
use acloud_files::names::validate_name;

#[derive(Clone, Copy)]
pub(crate) enum Naming {
    Exact,
    Free,
}

const DIR_MIME: &str = "httpd/unix-directory";

const INSERT_DIR: &str = include_str!("../../sql/files/insert_dir.sql");

impl Files {
    pub async fn create_dir(&self, user_id: i64, parent_id: i64, name: &str) -> Result<Entry> {
        let (locked, entry) = self
            .begin_dir(user_id, parent_id, name, Naming::Exact)
            .await?;
        locked.tx.commit().await?;
        Ok(entry)
    }

    pub(crate) async fn begin_dir(
        &self,
        user_id: i64,
        parent_id: i64,
        name: &str,
        naming: Naming,
    ) -> Result<(Locked, Entry)> {
        let name = validate_name(name)?;
        let mut locked = self.begin_locked(user_id, &[parent_id]).await?;
        let parent = locked.get(parent_id)?;
        parent.require(Permissions::CREATE)?;
        require_live_dir(parent)?;
        let owner_id = parent.node.owner_id;
        self.require_unlocked(&mut locked, user_id, &[Spot::NewIn(parent_id)])
            .await?;
        require_depth(&mut locked.tx, parent_id, 0).await?;
        require_node_room(&mut locked.tx, owner_id, 1).await?;
        let name = match naming {
            Naming::Exact => name,
            Naming::Free => free_name(&mut locked.tx, parent_id, &name).await?,
        };
        let name = name.as_str();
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
        record(&mut locked.tx, id, user_id, "created", None).await?;
        let entry = read::find(&mut locked.tx, user_id, id).await?;
        Ok((locked, entry))
    }
}
