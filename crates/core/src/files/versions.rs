use super::txn::bump;
use super::{Entry, Files, Permissions, Version, read};
use crate::{Error, Result};
use acloud_files::locks::Spot;

const MAX_VERSIONS: i64 = 20;

const TAKE_VERSION: &str = include_str!("../../sql/files/take_version.sql");

const PUSH_CURRENT: &str = include_str!("../../sql/files/push_current_version.sql");

const SWAP_CONTENT: &str = include_str!("../../sql/files/swap_content.sql");

const FIND_VERSION: &str = "SELECT id, node_id, blob, size, mtime FROM versions WHERE id = $1";

const LIST_VERSIONS: &str = include_str!("../../sql/files/list_versions.sql");

#[derive(sqlx::FromRow)]
struct Taken {
    #[sqlx(flatten)]
    version: Version,
    checksum: Option<String>,
}

impl Files {
    pub async fn versions(&self, user_id: i64, node_id: i64) -> Result<Vec<Version>> {
        let mut conn = self.db.acquire().await?;
        read::find(&mut conn, user_id, node_id).await?;
        Ok(sqlx::query_as(LIST_VERSIONS)
            .bind(node_id)
            .fetch_all(&mut *conn)
            .await?)
    }

    pub async fn version(&self, user_id: i64, version_id: i64) -> Result<(Entry, Version)> {
        let version: Version = sqlx::query_as(FIND_VERSION)
            .bind(version_id)
            .fetch_optional(&self.db)
            .await?
            .ok_or(Error::NotFound)?;
        let mut conn = self.db.acquire().await?;
        let entry = read::find(&mut conn, user_id, version.node_id).await?;

        Ok((entry, version))
    }

    pub async fn restore_version(&self, user_id: i64, version_id: i64) -> Result<Entry> {
        let node_id: i64 = sqlx::query_scalar("SELECT node_id FROM versions WHERE id = $1")
            .bind(version_id)
            .fetch_one(&self.db)
            .await?;
        let mut locked = self.begin_locked(user_id, &[node_id]).await?;
        let held = locked.get(node_id)?.clone();
        held.require(Permissions::UPDATE)?;
        let Some(parent_id) = held.node.parent_id.filter(|_| held.is_reachable) else {
            return Err(Error::NotFound);
        };
        self.require_unlocked(&mut locked, user_id, &[Spot::Node(node_id)])
            .await?;
        let Taken { version, checksum } = sqlx::query_as(TAKE_VERSION)
            .bind(version_id)
            .bind(node_id)
            .fetch_optional(&mut *locked.tx)
            .await?
            .ok_or(Error::Changed)?;
        sqlx::query(PUSH_CURRENT)
            .bind(node_id)
            .bind(&version.blob)
            .bind(MAX_VERSIONS)
            .execute(&mut *locked.tx)
            .await?;
        sqlx::query(SWAP_CONTENT)
            .bind(node_id)
            .bind(&version.blob)
            .bind(version.size)
            .bind(version.mtime)
            .bind(&checksum)
            .bind(user_id)
            .execute(&mut *locked.tx)
            .await?;
        bump(&mut locked.tx, parent_id, version.size - held.node.size).await?;
        let entry = read::find(&mut locked.tx, user_id, node_id).await?;
        locked.tx.commit().await?;
        Ok(entry)
    }
}
