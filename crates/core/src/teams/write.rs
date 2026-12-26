use sqlx::PgConnection;

use super::{TeamFolder, Teams};
use crate::files::names::validate_name;
use crate::secret::{random_token, unix_now};
use crate::{Error, Result};
use acloud_base::rights::commit_rights;

const DIR_MIME: &str = "httpd/unix-directory";

const INSERT_ACCOUNT: &str = "INSERT INTO users (username, display_name, password, is_disabled, is_team, quota_bytes, created_at) \
     VALUES ($1, $2, '!', TRUE, TRUE, $3, $4) RETURNING id";

const INSERT_ROOT: &str = "INSERT INTO nodes (owner_id, name, is_dir, mime, etag, mtime, created_at) \
     VALUES ($1, '', TRUE, $2, fresh_etag(), $3, $3) RETURNING id";

const INSERT_FOLDER_NODE: &str = "INSERT INTO nodes (owner_id, parent_id, name, is_dir, mime, etag, mtime, created_at) \
     VALUES ($1, $2, $3, TRUE, $4, fresh_etag(), $5, $5) RETURNING id";

const INSERT_TEAM: &str = "INSERT INTO team_folders (account_id, node_id, name, created_at) VALUES ($1, $2, $3, $4) RETURNING id";

const ACCOUNT_OF: &str =
    "SELECT account_id, node_id FROM team_folders WHERE id = $1 AND deleted_at IS NULL";

const ACCOUNT_ANY: &str = "SELECT account_id, node_id, deleted_at FROM team_folders WHERE id = $1";

const UPSERT_ROLE: &str = "INSERT INTO team_folder_groups (team_id, group_id, permissions) VALUES ($1, $2, $3) \
     ON CONFLICT (team_id, group_id) DO UPDATE SET permissions = excluded.permissions";

const UPSERT_SHARE: &str = "INSERT INTO shares (node_id, sharer_id, group_id, permissions, created_at) \
     VALUES ($1, $2, $3, $4, $5) \
     ON CONFLICT (group_id, node_id) WHERE group_id IS NOT NULL DO UPDATE SET permissions = excluded.permissions";

const BUMP_FOLDER: &str = "UPDATE nodes SET etag = fresh_etag() WHERE id = $1";

fn valid_quota(quota: Option<i64>) -> Result<()> {
    if quota.is_some_and(|bytes| bytes < 0) {
        return Err(Error::invalid("quota", "use zero or more bytes"));
    }
    Ok(())
}

fn valid_permissions(permissions: i32) -> Result<()> {
    if (1..=31).contains(&permissions) && permissions & 1 == 1 {
        Ok(())
    } else {
        Err(Error::invalid("permissions", "read access is required"))
    }
}

async fn insert_all(
    tx: &mut PgConnection,
    name: &str,
    quota: Option<i64>,
    now: i64,
) -> Result<i64> {
    let username = format!("~team-{}", random_token(16).to_lowercase());
    let account: i64 = sqlx::query_scalar(INSERT_ACCOUNT)
        .bind(username)
        .bind(name)
        .bind(quota)
        .bind(now)
        .fetch_one(&mut *tx)
        .await?;
    let root: i64 = sqlx::query_scalar(INSERT_ROOT)
        .bind(account)
        .bind(DIR_MIME)
        .bind(now)
        .fetch_one(&mut *tx)
        .await?;
    let node: i64 = sqlx::query_scalar(INSERT_FOLDER_NODE)
        .bind(account)
        .bind(root)
        .bind(name)
        .bind(DIR_MIME)
        .bind(now)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query_scalar(INSERT_TEAM)
        .bind(account)
        .bind(node)
        .bind(name)
        .bind(now)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| Error::from(error).or_exists(name))
}

impl Teams {
    pub async fn create(&self, name: &str, quota: Option<i64>) -> Result<TeamFolder> {
        let name = validate_name(name)?;
        valid_quota(quota)?;
        let mut tx = self.db.begin().await?;
        let id = insert_all(&mut tx, &name, quota, unix_now()).await?;
        tx.commit().await?;
        self.find(id).await
    }

    pub async fn rename(&self, id: i64, name: &str) -> Result<TeamFolder> {
        let name = validate_name(name)?;
        let (account, node): (i64, i64) = sqlx::query_as(ACCOUNT_OF)
            .bind(id)
            .fetch_one(&self.db)
            .await?;
        let mut locked = self.files.begin_owner(account).await?;
        sqlx::query("UPDATE team_folders SET name = $2 WHERE id = $1")
            .bind(id)
            .bind(&name)
            .execute(&mut *locked.tx)
            .await
            .map_err(|error| Error::from(error).or_exists(&name))?;
        sqlx::query("UPDATE nodes SET name = $2, etag = fresh_etag() WHERE id = $1")
            .bind(node)
            .bind(&name)
            .execute(&mut *locked.tx)
            .await?;
        sqlx::query("UPDATE users SET display_name = $2 WHERE id = $1")
            .bind(account)
            .bind(&name)
            .execute(&mut *locked.tx)
            .await?;
        locked.tx.commit().await?;
        self.find(id).await
    }

    pub async fn set_quota(&self, id: i64, quota: Option<i64>) -> Result<TeamFolder> {
        valid_quota(quota)?;
        let (account, _): (i64, i64) = sqlx::query_as(ACCOUNT_OF)
            .bind(id)
            .fetch_one(&self.db)
            .await?;
        sqlx::query("UPDATE users SET quota_bytes = $2 WHERE id = $1")
            .bind(account)
            .bind(quota)
            .execute(&self.db)
            .await?;
        self.find(id).await
    }

    pub async fn set_group(&self, id: i64, group_id: i64, permissions: i32) -> Result<TeamFolder> {
        valid_permissions(permissions)?;
        let (account, node): (i64, i64) = sqlx::query_as(ACCOUNT_OF)
            .bind(id)
            .fetch_one(&self.db)
            .await?;
        let mut locked = self.files.begin_owner(account).await?;
        sqlx::query_scalar::<_, i64>("SELECT id FROM groups WHERE id = $1")
            .bind(group_id)
            .fetch_one(&mut *locked.tx)
            .await?;
        sqlx::query(UPSERT_ROLE)
            .bind(id)
            .bind(group_id)
            .bind(permissions)
            .execute(&mut *locked.tx)
            .await?;
        sqlx::query(UPSERT_SHARE)
            .bind(node)
            .bind(account)
            .bind(group_id)
            .bind(permissions)
            .bind(unix_now())
            .execute(&mut *locked.tx)
            .await?;
        sqlx::query(BUMP_FOLDER)
            .bind(node)
            .execute(&mut *locked.tx)
            .await?;
        locked.tx.commit().await?;
        self.find(id).await
    }

    pub async fn remove_group(&self, id: i64, group_id: i64) -> Result<TeamFolder> {
        let (account, node): (i64, i64) = sqlx::query_as(ACCOUNT_OF)
            .bind(id)
            .fetch_one(&self.db)
            .await?;
        let mut locked = self.files.begin_owner(account).await?;
        sqlx::query("DELETE FROM team_folder_groups WHERE team_id = $1 AND group_id = $2")
            .bind(id)
            .bind(group_id)
            .execute(&mut *locked.tx)
            .await?;
        sqlx::query("DELETE FROM shares WHERE node_id = $1 AND group_id = $2")
            .bind(node)
            .bind(group_id)
            .execute(&mut *locked.tx)
            .await?;
        sqlx::query(BUMP_FOLDER)
            .bind(node)
            .execute(&mut *locked.tx)
            .await?;
        locked.tx.commit().await?;
        self.find(id).await
    }

    pub async fn delete(&self, id: i64) -> Result<()> {
        let (account, node): (i64, i64) = sqlx::query_as(ACCOUNT_OF)
            .bind(id)
            .fetch_one(&self.db)
            .await?;
        let mut locked = self.files.begin_owner(account).await?;
        let now = unix_now();
        sqlx::query("UPDATE nodes SET trashed_at = $2, etag = fresh_etag() WHERE id = $1")
            .bind(node)
            .bind(now)
            .execute(&mut *locked.tx)
            .await?;
        sqlx::query("UPDATE team_folders SET deleted_at = $2 WHERE id = $1")
            .bind(id)
            .bind(now)
            .execute(&mut *locked.tx)
            .await?;
        locked.tx.commit().await?;
        Ok(())
    }

    pub async fn restore(&self, id: i64) -> Result<TeamFolder> {
        let (account, node, deleted): (i64, i64, Option<i64>) = sqlx::query_as(ACCOUNT_ANY)
            .bind(id)
            .fetch_one(&self.db)
            .await?;
        if deleted.is_none() {
            return Err(Error::NotFound);
        }
        let mut locked = self.files.begin_owner(account).await?;
        let name: String = sqlx::query_scalar("SELECT name FROM team_folders WHERE id = $1")
            .bind(id)
            .fetch_one(&mut *locked.tx)
            .await?;
        sqlx::query("UPDATE team_folders SET deleted_at = NULL WHERE id = $1")
            .bind(id)
            .execute(&mut *locked.tx)
            .await
            .map_err(|error| Error::from(error).or_exists(&name))?;
        sqlx::query("UPDATE nodes SET trashed_at = NULL, etag = fresh_etag() WHERE id = $1")
            .bind(node)
            .execute(&mut *locked.tx)
            .await?;
        locked.tx.commit().await?;
        self.find(id).await
    }

    pub async fn purge(&self, id: i64) -> Result<()> {
        let (account, _, deleted): (i64, i64, Option<i64>) = sqlx::query_as(ACCOUNT_ANY)
            .bind(id)
            .fetch_one(&self.db)
            .await?;
        if deleted.is_none() {
            return Err(Error::Forbidden);
        }
        let mut locked = self.files.begin_owner(account).await?;
        sqlx::query("DELETE FROM users WHERE id = $1 AND is_team")
            .bind(account)
            .execute(&mut *locked.tx)
            .await?;
        commit_rights(locked.tx).await?;
        Ok(())
    }

    pub async fn purge_deleted(&self, before: i64) -> Result<u64> {
        let ids: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM team_folders WHERE deleted_at IS NOT NULL AND deleted_at < $1",
        )
        .bind(before)
        .fetch_all(&self.db)
        .await?;
        let mut removed = 0;
        for id in ids {
            match self.purge(id).await {
                Ok(()) => removed += 1,
                Err(Error::NotFound) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(removed)
    }
}
