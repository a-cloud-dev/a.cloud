use std::collections::HashMap;
use std::time::{Duration, Instant};

use acloud_base::audit::{Event, Outcome, append};
use acloud_base::secret::unix_now;
use acloud_base::{Db, Error, Result, Tx};
use sqlx::PgConnection;

use crate::users::deletion::{Fate, receiving};
use crate::{Destination, Homes, Way};

const BEGIN: &str = include_str!("../sql/leaving/begin.sql");
const NEXT: &str = include_str!("../sql/leaving/next.sql");
const FAILED: &str = include_str!("../sql/leaving/failed.sql");
const PROGRESS: &str = include_str!("../sql/leaving/progress.sql");
const AGAIN: &str = include_str!("../sql/leaving/again.sql");
const WENT_WELL: &str = include_str!("../sql/leaving/went_well.sql");
const RUNNING: &str = include_str!("../sql/leaving/running.sql");
const REDIRECT: &str = include_str!("../sql/leaving/redirect.sql");
const CATCH: &str =
    "SELECT account FROM accounts_leaving WHERE account = $1 FOR UPDATE SKIP LOCKED";
const TAKEN_BACK: &str = "UPDATE accounts_leaving SET earlier = NULL WHERE account = $1";
const IS_LEAVING: &str = "SELECT EXISTS (SELECT FROM accounts_leaving WHERE account = $1)";
const REMOVE: &str = "DELETE FROM users WHERE id = $1";
const LET_GO_OF_THE_VANISHED: &str = "SET LOCAL idle_in_transaction_session_timeout = '30s'";

pub const MOST_ENTRIES: i64 = 1000;
const MOST_HALVINGS: i32 = 10;
const STUCK_AFTER: i32 = 3;
const WHILE_SOMEBODY_WAITS: Duration = Duration::from_secs(3);
const SOMEBODY_ELSE_STEPS: Duration = Duration::from_millis(50);

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Progress {
    pub account: i64,
    pub all: i64,
    pub done: i64,
    failures: i32,
    pub due_at: i64,
    to_user: Option<i64>,
    to_team: Option<i64>,
    pub receiver_name: Option<String>,
    pub is_receiver_gone: bool,
    keeps_failing: bool,
}

impl Progress {
    pub const fn has_a_way_out(&self) -> bool {
        self.is_receiver_gone || self.keeps_failing
    }

    pub const fn fate(&self) -> Fate {
        fate_of(self.to_user, self.to_team)
    }

    pub const fn is_stuck(&self) -> bool {
        self.failures >= STUCK_AFTER
    }
}

#[derive(Clone, Copy, sqlx::FromRow)]
pub(crate) struct Running {
    to_user: Option<i64>,
    to_team: Option<i64>,
    receiver: Option<i64>,
    pub is_receiver_gone: bool,
    keeps_failing: bool,
}

impl Running {
    pub const fn has_a_way_out(&self) -> bool {
        self.is_receiver_gone || self.keeps_failing
    }

    pub const fn fate(&self) -> Fate {
        fate_of(self.to_user, self.to_team)
    }

    pub const fn is_hand_over(&self) -> bool {
        self.receiver.is_some()
    }
}

const fn fate_of(user: Option<i64>, team: Option<i64>) -> Fate {
    match (user, team) {
        (Some(user), _) => Fate::ToUser(user),
        (None, Some(team)) => Fate::ToTeamFolder(team),
        (None, None) => Fate::Keep,
    }
}

const fn targets(fate: Fate) -> (Option<i64>, Option<i64>) {
    match fate {
        Fate::ToUser(user) => (Some(user), None),
        Fate::ToTeamFolder(team) => (None, Some(team)),
        Fate::Keep => (None, None),
    }
}

#[derive(sqlx::FromRow)]
struct Leaver {
    account: i64,
    begun_by: Option<i64>,
    begun_by_name: String,
    failures: i32,
    is_team: bool,
    username: String,
    display_name: String,
    to_user: Option<i64>,
    to_team: Option<i64>,
    receiver: Option<i64>,
    folder: Option<i64>,
    earlier: Option<i64>,
    object: i64,
    name: String,
}

impl Leaver {
    fn way(&self) -> Option<Way> {
        Some(Way {
            from: self.account,
            to: self.receiver?,
            folder: self.folder?,
        })
    }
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
    let found: Vec<Progress> = sqlx::query_as(PROGRESS)
        .bind(accounts)
        .bind(unix_now())
        .fetch_all(c)
        .await?;
    Ok(found.into_iter().map(|one| (one.account, one)).collect())
}

pub(crate) async fn mark(
    c: &mut PgConnection,
    account: i64,
    by: Option<i64>,
    fate: Fate,
    into: Option<Destination>,
) -> Result<bool> {
    let (user, team) = targets(fate);
    let marked = sqlx::query(BEGIN)
        .bind(account)
        .bind(unix_now())
        .bind(by)
        .bind(user)
        .bind(team)
        .bind(into.map(|into| into.owner))
        .bind(into.map(|into| into.folder))
        .execute(c)
        .await?;
    Ok(marked.rows_affected() > 0)
}

pub(crate) async fn catch(c: &mut PgConnection, account: i64) -> Result<bool> {
    let caught: Option<i64> = sqlx::query_scalar(CATCH)
        .bind(account)
        .fetch_optional(c)
        .await?;
    Ok(caught.is_some())
}

pub(crate) async fn running(c: &mut PgConnection, account: i64) -> Result<Option<Running>> {
    Ok(sqlx::query_as(RUNNING)
        .bind(account)
        .bind(unix_now())
        .fetch_optional(c)
        .await?)
}

pub(crate) async fn redirect(
    c: &mut PgConnection,
    account: i64,
    fate: Fate,
    receiver: Option<i64>,
) -> Result<()> {
    let (user, team) = targets(fate);
    sqlx::query(REDIRECT)
        .bind(account)
        .bind(user)
        .bind(team)
        .bind(receiver)
        .execute(c)
        .await?;
    Ok(())
}

pub(crate) async fn again(c: &mut PgConnection, account: i64) -> Result<()> {
    sqlx::query(AGAIN).bind(account).execute(c).await?;
    Ok(())
}

pub async fn begin(tx: &mut Tx, homes: &dyn Homes, account: i64, event: Event) -> Result<()> {
    let is_new = mark(tx.conn().await?, account, event.actor_id, Fate::Keep, None).await?;
    if !is_new {
        return again(tx.conn().await?, account).await;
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
        let most = (self.most >> leaver.failures.clamp(0, MOST_HALVINGS)).max(1);
        let is_done = self.worked_off(tx, leaver, most).await?;
        let c = tx.conn().await?;
        if !is_done {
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

    async fn worked_off(&self, tx: &mut Tx, leaver: &Leaver, most: i64) -> Result<bool> {
        let account = leaver.account;
        if let Some(earlier) = leaver.earlier {
            if self.homes.take_back(tx, account, earlier, most).await? {
                sqlx::query(TAKEN_BACK)
                    .bind(account)
                    .execute(tx.conn().await?)
                    .await?;
            }
            return Ok(false);
        }
        let Some(way) = leaver.way() else {
            tx.hold(&[account]).await?;
            return self.homes.clear(tx, account, most).await;
        };
        tx.hold(&[way.from, way.to]).await?;
        let fate = fate_of(leaver.to_user, leaver.to_team);
        let to = receiving(tx.conn().await?, fate).await?;
        if !self.homes.hand(tx, way, most).await? {
            return Ok(false);
        }
        let label = farewell_label(&leaver.display_name, &leaver.username);
        self.homes.arrive(tx, way, to, &label).await?;
        Ok(true)
    }
}

pub(crate) fn farewell_label(display: &str, username: &str) -> String {
    format!("Files of {display} ({username})")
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
