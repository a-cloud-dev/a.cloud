use std::time::Duration;

use acloud_base::secret::unix_now;
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};
use sqlx::PgPool;

const MOST_BYTES_AN_HOUR: i64 = 10 * 1024 * 1024 * 1024;
const HOUR: i64 = 60 * 60;
const MINUTE: i64 = 60;
const RENEW_EVERY: Duration = Duration::from_secs(10);
const FORGOTTEN_AFTER_SECONDS: i64 = 60;
const ONE_AT_A_TIME: &str = "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))";
const RUNNING: &str = "SELECT EXISTS (SELECT 1 FROM plugin_rewrites
    WHERE person_id = $1 AND renewed_at > $2)";
const FULL_SINCE: &str = "SELECT max(written_at) FROM (
        SELECT written_at, sum(bytes) OVER (ORDER BY written_at DESC, id DESC) AS newer
        FROM plugin_rewrites WHERE person_id = $1 AND written_at > $2
    ) counted WHERE newer > $3";
const BEGIN: &str = "INSERT INTO plugin_rewrites (person_id, bytes, written_at, renewed_at)
    VALUES ($1, $2, $3, $3) RETURNING id";
const RENEW: &str = "UPDATE plugin_rewrites SET renewed_at = $2 WHERE id = $1";
const FINISH: &str = "UPDATE plugin_rewrites SET renewed_at = NULL WHERE id = $1";
const GIVE_BACK: &str = "DELETE FROM plugin_rewrites WHERE id = $1";
const FORGET: &str = "DELETE FROM plugin_rewrites WHERE written_at <= $1";

pub(super) struct Rewriting {
    db: PgPool,
    id: i64,
    is_open: bool,
}

fn over_the_limit(full_since: i64, now: i64) -> CapabilityError {
    let minutes = (full_since + HOUR - now + MINUTE - 1) / MINUTE;
    let unit = if minutes == 1 { "minute" } else { "minutes" };
    CapabilityError::Limit(format!(
        "10 GiB of large files an hour at most, it goes on in {minutes} {unit}"
    ))
}

impl Rewriting {
    pub(super) async fn begin(db: &PgPool, person: i64, bytes: i64) -> CapabilityResult<Self> {
        let now = unix_now();
        let mut tx = db.begin().await?;
        sqlx::query(ONE_AT_A_TIME)
            .bind(format!("rewrites|{person}"))
            .execute(&mut *tx)
            .await?;
        let is_running: bool = sqlx::query_scalar(RUNNING)
            .bind(person)
            .bind(now - FORGOTTEN_AFTER_SECONDS)
            .fetch_one(&mut *tx)
            .await?;
        if is_running {
            return Err(CapabilityError::Limit(
                "another large file of yours is being saved, try again in a moment".into(),
            ));
        }
        let full_since: Option<i64> = sqlx::query_scalar(FULL_SINCE)
            .bind(person)
            .bind(now - HOUR)
            .bind(MOST_BYTES_AN_HOUR - bytes)
            .fetch_one(&mut *tx)
            .await?;
        if let Some(full_since) = full_since {
            return Err(over_the_limit(full_since, now));
        }
        let id = sqlx::query_scalar(BEGIN)
            .bind(person)
            .bind(bytes)
            .bind(now)
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Self {
            db: db.clone(),
            id,
            is_open: true,
        })
    }

    pub(super) async fn during<T>(&self, work: impl Future<Output = T>) -> T {
        tokio::select! {
            done = work => done,
            never = self.stay() => never,
        }
    }

    async fn stay(&self) -> ! {
        loop {
            tokio::time::sleep(RENEW_EVERY).await;
            let renewed = sqlx::query(RENEW).bind(self.id).bind(unix_now());
            if let Err(error) = renewed.execute(&self.db).await {
                tracing::warn!(%error, "a long save could not be renewed");
            }
        }
    }

    pub(super) async fn finish(mut self) {
        self.is_open = false;
        close(&self.db, FINISH, self.id).await;
    }

    pub(super) async fn give_back(mut self) {
        self.is_open = false;
        close(&self.db, GIVE_BACK, self.id).await;
    }
}

impl Drop for Rewriting {
    fn drop(&mut self) {
        if !self.is_open {
            return;
        }
        let (db, id) = (self.db.clone(), self.id);
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move { close(&db, GIVE_BACK, id).await });
        }
    }
}

async fn close(db: &PgPool, statement: &'static str, id: i64) {
    if let Err(error) = sqlx::query(statement).bind(id).execute(db).await {
        tracing::warn!(%error, "a finished save counts as running for a minute");
    }
}

pub(super) async fn forget(db: &PgPool, now: i64) -> CapabilityResult<()> {
    sqlx::query(FORGET).bind(now - HOUR).execute(db).await?;
    Ok(())
}
