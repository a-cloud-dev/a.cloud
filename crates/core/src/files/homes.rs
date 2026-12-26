use acloud_base::Ctx;
use acloud_base::secret::fresh_etag;
use acloud_files::{Which, find};
use acloud_people::{Destination, Handed, Homes, Turn};
use async_trait::async_trait;
use sqlx::PgConnection;

use super::Files;
use super::transfer::move_account_tree;
use crate::{Error, Result};

#[async_trait]
impl Homes for Files {
    async fn open(&self, c: &mut PgConnection, user: i64, at: i64) -> Result<()> {
        sqlx::query(
            "INSERT INTO nodes (owner_id, name, is_dir, mime, etag, mtime, created_at)
             VALUES ($1, '', TRUE, 'httpd/unix-directory', $2, $3, $3)",
        )
        .bind(user)
        .bind(fresh_etag())
        .bind(at)
        .execute(c)
        .await?;
        Ok(())
    }

    async fn turn(&self, owners: &[i64]) -> Turn {
        Box::new(self.gate().enter(owners).await)
    }

    async fn hand_over(
        &self,
        c: &mut PgConnection,
        from: i64,
        to: Destination,
        label: &str,
    ) -> Result<Handed> {
        let moved = move_account_tree(c, from, to.owner, to.folder, label).await?;
        Ok(Handed {
            nodes: moved.nodes,
            bytes: moved.bytes,
        })
    }

    async fn require_folders(&self, user: i64, folders: &[i64]) -> Result<()> {
        let mut c = self.db.acquire().await?;
        let ctx = Ctx::person(user, &self.iam);
        let found = find(&mut c, &ctx, Which::Ids(folders)).await?;
        if folders
            .iter()
            .any(|id| found.iter().all(|one| one.node.id != *id))
        {
            return Err(Error::NotFound);
        }
        let is_open = |one: &acloud_files::Entry| one.node.is_dir && one.node.trashed_at.is_none();
        if found.iter().all(is_open) {
            Ok(())
        } else {
            Err(Error::invalid("folders", "only folders can be chosen"))
        }
    }
}
