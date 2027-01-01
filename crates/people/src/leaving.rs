use std::collections::HashMap;
use std::time::{Duration, Instant};

use acloud_base::audit::{Event, Outcome, append};
use acloud_base::secret::unix_now;
use acloud_base::{Db, Error, Result, Tx};
use sqlx::PgConnection;

use crate::Homes;
use crate::users::deletion::Fate;

const BEGIN: &str = include_str!("../sql/leaving/begin.sql");
const NEXT: &str = include_str!("../sql/leaving/next.sql");
const FAILED: &str = include_str!("../sql/leaving/failed.sql");
const PROGRESS: &str = include_str!("../sql/leaving/progress.sql");
const AGAIN: &str = "UPDATE accounts_leaving SET due_at = 0 WHERE account = $1";
const WENT_WELL: &str =
    "UPDATE accounts_leaving SET failures = failures - 1 WHERE account = $1 AND failures > 0";
const IS_LEAVING: &str = "SELECT EXISTS (SELECT FROM accounts_leaving WHERE account = $1)";
const REMOVE: &str = "DELETE FROM users WHERE id = $1";
const LET_GO_OF_THE_VANISHED: &str = "SET LOCAL idle_in_transaction_session_timeout = '30s'";

pub const MOST_ENTRIES: i64 = 1000;
const MOST_HALVINGS: i32 = 6;
const STUCK_AFTER: i32 = 3;
const WHILE_SOMEBODY_WAITS: Duration = Duration::from_secs(3);
const SOMEBODY_ELSE_STEPS: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Progress {
    pub account: i64,
    pub all: i64,
    pub done: i64,
    failures: i32,
    pub due_at: i64,
}

impl Progress {
    pub const fn is_stuck(&self) -> bool {
        self.failures >= STUCK_AFTER
    }
}

#[derive(sqlx::FromRow)]
struct Leaver {
    account: i64,
    begun_by: Option<i64>,
    begun_by_name: String,
    failures: i32,
    is_team: bool,
    object: i64,
    name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Went,
    Gone,
    Waits,
    Failed,
}

struct Broken {
    account: Option<i64>,
    error: Error,
}

impl From<Error> for Broken {
    fn from(error: Error) -> Self {
        Self {
            account: None,
            error,
        }
    }
}

pub async fn progress_of(c: &mut PgConnection, accounts: &[i64]) -> Result<HashMap<i64, Progress>> {
    let found: Vec<Progress> = sqlx::query_as(PROGRESS).bind(accounts).fetch_all(c).await?;
    Ok(found.into_iter().map(|one| (one.account, one)).collect())
}

pub(crate) async fn mark(
    c: &mut PgConnection,
    account: i64,
    by: Option<i64>,
    fate: Fate,
) -> Result<bool> {
    let (user, team) = match fate {
        Fate::ToUser(user) => (Some(user), None),
        Fate::ToTeamFolder(team) => (None, Some(team)),
        Fate::Keep => (None, None),
    };
    let marked = sqlx::query(BEGIN)
        .bind(account)
        .bind(unix_now())
        .bind(by)
        .bind(user)
        .bind(team)
        .execute(c)
        .await?;
    Ok(marked.rows_affected() > 0)
}

pub async fn begin(tx: &mut Tx, homes: &dyn Homes, account: i64, event: Event) -> Result<()> {
    let is_new = mark(tx.conn().await?, account, event.actor_id, Fate::Keep).await?;
    if !is_new {
        sqlx::query(AGAIN)
            .bind(account)
            .execute(tx.conn().await?)
            .await?;
        return Ok(());
    }
    homes.close(tx, account).await?;
    append(tx.conn().await?, &[event]).await
}

#[derive(Clone, Copy)]
pub struct Steps<'a> {
    pub base: &'a Db,
    pub homes: &'a dyn Homes,
    pub most: i64,
}

impl Steps<'_> {
    pub async fn work(&self, longest: Duration) -> Result<u64> {
        let since = Instant::now();
        let mut gone = 0;
        while since.elapsed() < longest {
            match self.step(None).await? {
                Step::Gone => gone += 1,
                Step::Went | Step::Failed => {}
                Step::Waits => break,
            }
        }
        Ok(gone)
    }

    pub async fn go_on_with(&self, account: i64) {
        let went = tokio::time::timeout(WHILE_SOMEBODY_WAITS, self.finish(account)).await;
        if let Ok(Err(error)) = went {
            tracing::warn!(account, %error, "the rest of this account is deleted later");
        }
    }

    pub async fn finish(&self, account: i64) -> Result<()> {
        while sqlx::query_scalar(IS_LEAVING)
            .bind(account)
            .fetch_one(&mut *self.base.connection().await?)
            .await?
        {
            match self.step(Some(account)).await? {
                Step::Went | Step::Gone => {}
                Step::Waits => tokio::time::sleep(SOMEBODY_ELSE_STEPS).await,
                Step::Failed => break,
            }
        }
        Ok(())
    }

    pub async fn step(&self, only: Option<i64>) -> Result<Step> {
        match self.try_step(only).await {
            Ok(step) => Ok(step),
            Err(Broken {
                account: Some(account),
                error,
            }) => {
                tracing::warn!(account, %error, "a step of deleting an account failed");
                sqlx::query(FAILED)
                    .bind(account)
                    .bind(unix_now())
                    .execute(&mut *self.base.connection().await?)
                    .await?;
                Ok(Step::Failed)
            }
            Err(Broken { error, .. }) => Err(error),
        }
    }

    async fn try_step(&self, only: Option<i64>) -> std::result::Result<Step, Broken> {
        let mut tx = self.base.begin();
        let Some(leaver) = picked(&mut tx, only).await? else {
            return Ok(Step::Waits);
        };
        let broke = |error| Broken {
            account: Some(leaver.account),
            error,
        };
        let step = self.clear(&mut tx, &leaver).await.map_err(broke)?;
        tx.commit().await.map_err(broke)?;
        Ok(step)
    }

    async fn clear(&self, tx: &mut Tx, leaver: &Leaver) -> Result<Step> {
        tx.hold(&[leaver.account]).await?;
        let most = self.most >> leaver.failures.clamp(0, MOST_HALVINGS);
        let is_empty = self.homes.clear(tx, leaver.account, most).await?;
        let c = tx.conn().await?;
        if !is_empty {
            sqlx::query(WENT_WELL)
                .bind(leaver.account)
                .execute(c)
                .await?;
            return Ok(Step::Went);
        }
        sqlx::query(REMOVE)
            .bind(leaver.account)
            .execute(&mut *c)
            .await?;
        append(c, &[erased(leaver)]).await?;
        Ok(Step::Gone)
    }
}

async fn picked(tx: &mut Tx, only: Option<i64>) -> Result<Option<Leaver>> {
    let c = tx.conn().await?;
    sqlx::query(LET_GO_OF_THE_VANISHED).execute(&mut *c).await?;
    Ok(sqlx::query_as(NEXT)
        .bind(unix_now())
        .bind(only)
        .fetch_optional(c)
        .await?)
}

fn erased(leaver: &Leaver) -> Event {
    let (action, kind) = if leaver.is_team {
        ("admin.team_folder.erased", "team_folder")
    } else {
        ("admin.user.erased", "user")
    };
    Event {
        actor_name: leaver.begun_by_name.clone(),
        ..Event::new(leaver.begun_by, action, Outcome::Ok)
    }
    .about(kind, &leaver.object.to_string(), &leaver.name)
}
