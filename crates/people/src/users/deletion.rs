use sqlx::PgConnection;

use super::{User, Users, require_an_admin};
use crate::leaving::{self, Progress};
use crate::sessions::end_all_and_forget_keys;
use crate::{By, Destination};
use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

const SECONDS_PER_DAY: i64 = 86_400;

const PLAN: &str = include_str!("../../sql/deletion_plan.sql");
const DELETED: &str = include_str!("../../sql/deleted_accounts.sql");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    ToUser(i64),
    ToTeamFolder(i64),
    Keep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct DeletionPlan {
    pub files: i64,
    pub folders: i64,
    pub bytes: i64,
    pub trashed_bytes: i64,
    pub version_bytes: i64,
    pub links: i64,
    pub shared_with_others: i64,
    pub app_tokens: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    HandsOver,
    Kept { purge_after: i64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeletedAccount {
    pub user: User,
    pub deleted_at: i64,
    pub files: i64,
    pub folders: i64,
    pub bytes: i64,
    pub leaving: Option<Progress>,
}

#[derive(sqlx::FromRow)]
struct DeletedRow {
    #[sqlx(flatten)]
    user: User,
    left_at: i64,
    files: i64,
    folders: i64,
    bytes: i64,
}

pub(super) async fn require_plain_account(conn: &mut PgConnection, id: i64) -> Result<()> {
    let found: Option<(bool, Option<i64>)> =
        sqlx::query_as("SELECT is_team, deleted_at FROM users WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(conn)
            .await?;
    match found {
        Some((false, None)) => Ok(()),
        _ => Err(Error::NotFound),
    }
}

pub(crate) async fn receiving(conn: &mut PgConnection, fate: Fate) -> Result<Destination> {
    let (query, id) = match fate {
        Fate::Keep => return Err(Error::NotFound),
        Fate::ToUser(user) => (
            "SELECT u.id, r.id FROM users u JOIN nodes r ON r.owner_id = u.id AND r.parent_id IS NULL
             WHERE u.id = $1 AND u.deleted_at IS NULL AND NOT u.is_team",
            user,
        ),
        Fate::ToTeamFolder(team) => (
            "SELECT account_id, node_id FROM team_folders WHERE id = $1 AND deleted_at IS NULL",
            team,
        ),
    };
    let (owner, folder) = sqlx::query_as(query).bind(id).fetch_one(conn).await?;
    Ok(Destination { owner, folder })
}

impl Users {
    pub async fn deletion_plan(&self, id: i64) -> Result<DeletionPlan> {
        Ok(sqlx::query_as(PLAN).bind(id).fetch_one(&self.db).await?)
    }

    pub async fn remove_own(&self, id: i64, retention_days: i64) -> Result<Outcome> {
        let system = By::System("the person's own account");
        self.remove(&system, id, Fate::Keep, retention_days).await
    }

    pub async fn remove(
        &self,
        by: &By<'_>,
        id: i64,
        fate: Fate,
        retention_days: i64,
    ) -> Result<Outcome> {
        if fate != Fate::Keep {
            self.begin_hand_over(by, id, fate).await?;
            self.steps().go_on_with(id).await;
            return Ok(Outcome::HandsOver);
        }
        let mut tx = self.base.begin();
        tx.hold(&[id]).await?;
        by.administer(&mut tx).await?;
        let c = tx.conn().await?;
        require_plain_account(c, id).await?;
        let outcome = keep(c, id, retention_days).await?;
        require_an_admin(c).await?;
        tx.commit().await?;
        Ok(outcome)
    }

    pub async fn deleted(&self) -> Result<Vec<DeletedAccount>> {
        let mut c = self.base.connection().await?;
        let rows: Vec<DeletedRow> = sqlx::query_as(DELETED).fetch_all(&mut *c).await?;
        let ids: Vec<i64> = rows.iter().map(|row| row.user.id).collect();
        let leaving = leaving::progress_of(&mut c, &ids).await?;
        Ok(rows
            .into_iter()
            .map(|row| DeletedAccount {
                leaving: leaving.get(&row.user.id).cloned(),
                user: row.user,
                deleted_at: row.left_at,
                files: row.files,
                folders: row.folders,
                bytes: row.bytes,
            })
            .collect())
    }

    pub async fn restore(&self, by: &By<'_>, id: i64) -> Result<User> {
        let mut tx = self.base.begin();
        tx.hold(&[id]).await?;
        by.administer(&mut tx).await?;
        let restored = sqlx::query_as(
            "UPDATE users SET deleted_at = NULL, is_disabled = FALSE \
             WHERE id = $1 AND deleted_at IS NOT NULL AND NOT is_team RETURNING *",
        )
        .bind(id)
        .fetch_one(tx.conn().await?)
        .await?;
        tx.commit().await?;
        Ok(restored)
    }
}

async fn keep(conn: &mut PgConnection, id: i64, retention_days: i64) -> Result<Outcome> {
    let now = shut(conn, id).await?;
    Ok(Outcome::Kept {
        purge_after: now.saturating_add(retention_days.max(1).saturating_mul(SECONDS_PER_DAY)),
    })
}

pub(super) async fn shut(conn: &mut PgConnection, id: i64) -> Result<i64> {
    let now = unix_now();
    sqlx::query("UPDATE users SET is_disabled = TRUE, deleted_at = $2 WHERE id = $1")
        .bind(id)
        .bind(now)
        .execute(&mut *conn)
        .await?;
    end_all_and_forget_keys(conn, id).await?;
    Ok(now)
}
