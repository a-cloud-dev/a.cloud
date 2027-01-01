use std::time::{Duration, Instant};

use sqlx::{PgConnection, Postgres, Transaction};

use crate::files::FileGifts;
use crate::files::kinds::{self, COMPARE_EVERY, ReadingState};
use crate::files::kinds_feed::relist;
use crate::files::kinds_settle::{settle, sweep};
use crate::files::kinds_walk::{Feed, Wanted, lock, walk};
use acloud_rights::Result as CapabilityResult;

const DUE: &str = include_str!("../../sql/kind_due.sql");
const NEXT: &str = include_str!("../../sql/kind_next_comparison.sql");
const EMIT: &str = include_str!("../../sql/kind_emit.sql");
const ENDED: &str = "DELETE FROM plugin_kind_grants
    WHERE given_at IS NOT NULL AND kinds = '{}' RETURNING tenant, plugin_id, person_id";
const ONLY_ONE: &str = "SELECT pg_try_advisory_xact_lock(hashtextextended('kind-comparison', 0))";
const STATE: &str = "SELECT sweep_after, counter, nudged FROM plugin_kind_grants
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND given_at IS NOT NULL";
const BEGUN: &str = "UPDATE plugin_kind_grants SET compare_at = $4, sweep_after = 0,
        compared_everyone = coalesce((SELECT generation FROM plugin_kind_wanted
            WHERE person_id = 0), 0),
        compared_own = coalesce((SELECT generation FROM plugin_kind_wanted
            WHERE person_id = $3), 0)
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3)";
const REACHED: &str = "UPDATE plugin_kind_grants
    SET look_at = $4, sweep_after = $5, nudged = $6, failures = 0, retry_at = 0
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3)";
const FAILED: &str = "UPDATE plugin_kind_grants
    SET failures = failures + 1,
        retry_at = $4 + 60000000 * (1::bigint << least(failures, 10))
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3)";
const EXPIRE: &str = "WITH expired AS (
        DELETE FROM plugin_kind_seen
        WHERE (tenant, plugin_id, person_id) = ($1, $2, $3)
            AND is_gone AND NOT is_shown AND NOT is_dirty AND gone_at < $4
        RETURNING seq
    )
    UPDATE plugin_kind_grants k
    SET pruned = greatest(k.pruned, (SELECT max(seq) FROM expired))
    WHERE (k.tenant, k.plugin_id, k.person_id) = ($1, $2, $3)";

const MICROS: i64 = 1_000_000;
const RECHECK: i64 = 60 * MICROS;
const KEPT_GONE: i64 = 30 * 24 * 3600 * MICROS;
const FOLDERS_IN_A_TURN: usize = 400;
const BATCHES_IN_A_TURN: usize = 4;
const TURN: Duration = Duration::from_millis(500);
const LONGEST_FOR_ONE: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Task {
    Look,
    Compare,
}

pub(super) async fn emit(
    c: &mut PgConnection,
    (tenant, plugin, person): (&str, &str, i64),
    name: &str,
    now: i64,
) -> CapabilityResult<()> {
    sqlx::query(EMIT)
        .bind(tenant)
        .bind(plugin)
        .bind(name)
        .bind(person.to_string())
        .bind(now)
        .execute(c)
        .await?;
    Ok(())
}

impl FileGifts {
    pub async fn watch_reading(&self, scope: &str, now: i64) {
        if let Err(error) = self.tell_ended(now).await {
            tracing::warn!(%error, "apps could not be told that reading ended");
        }
        self.look_at_due(scope, now).await;
        self.compare_one_after_another(scope, now).await;
    }

    async fn look_at_due(&self, scope: &str, now: i64) {
        let started = Instant::now();
        for (tenant, plugin, person) in self.due_feeds(scope, now).await {
            let tx = match self.access.db.begin().await {
                Ok(tx) => tx,
                Err(error) => {
                    tracing::warn!(%error, "the files apps read could not be looked at");
                    return;
                }
            };
            let feed = Feed {
                tenant: &tenant,
                plugin: &plugin,
                person,
            };
            self.attempt(tx, feed, (Task::Look, now)).await;
            if started.elapsed() >= TURN {
                return;
            }
        }
    }

    async fn tell_ended(&self, now: i64) -> CapabilityResult<()> {
        let mut tx = self.access.db.begin().await?;
        let ended: Vec<(String, String, i64)> = sqlx::query_as(ENDED).fetch_all(&mut *tx).await?;
        for (tenant, plugin, person) in &ended {
            let whose = (tenant.as_str(), plugin.as_str(), *person);
            emit(&mut tx, whose, "reading.ended", now).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn due_feeds(&self, scope: &str, now: i64) -> Vec<(String, String, i64)> {
        let found: Result<Vec<(String, String, i64, i64)>, _> = sqlx::query_as(DUE)
            .bind(scope)
            .bind(now - RECHECK)
            .bind(now)
            .fetch_all(&self.access.db)
            .await;
        match found {
            Ok(due) => due
                .into_iter()
                .map(|(tenant, plugin, person, _)| (tenant, plugin, person))
                .collect(),
            Err(error) => {
                tracing::warn!(%error, "the files apps read could not be listed");
                Vec::new()
            }
        }
    }

    async fn compare_one_after_another(&self, scope: &str, now: i64) {
        let started = Instant::now();
        while started.elapsed() < TURN {
            match self.next_comparison(scope, now).await {
                Ok(true) => {}
                Ok(false) => return,
                Err(error) => {
                    tracing::warn!(%error, "a comparison of the files apps read failed");
                    return;
                }
            }
        }
    }

    async fn next_comparison(&self, scope: &str, now: i64) -> CapabilityResult<bool> {
        let mut tx = self.access.db.begin().await?;
        let is_alone: bool = sqlx::query_scalar(ONLY_ONE).fetch_one(&mut *tx).await?;
        if !is_alone {
            return Ok(false);
        }
        let waiting: Vec<(String, String, i64)> = sqlx::query_as(NEXT)
            .bind(scope)
            .bind(now)
            .fetch_all(&mut *tx)
            .await?;
        for (tenant, plugin, person) in &waiting {
            let feed = Feed {
                tenant,
                plugin,
                person: *person,
            };
            if lock(&mut tx, feed).await? {
                return Ok(self.attempt(tx, feed, (Task::Compare, now)).await);
            }
        }
        Ok(false)
    }

    async fn attempt(
        &self,
        mut tx: Transaction<'static, Postgres>,
        feed: Feed<'_>,
        (task, now): (Task, i64),
    ) -> bool {
        let step = async {
            let is_done = self.advance(&mut tx, feed, (task, now)).await?;
            if is_done {
                tx.commit().await?;
            } else {
                tx.rollback().await?;
            }
            CapabilityResult::Ok(is_done)
        };
        let error = match tokio::time::timeout(LONGEST_FOR_ONE, step).await {
            Ok(Ok(is_done)) => return is_done,
            Ok(Err(error)) => error.to_string(),
            Err(_) => "it took too long".to_owned(),
        };
        self.note_failure(feed, &error, now).await;
        false
    }

    async fn note_failure(&self, feed: Feed<'_>, error: &str, now: i64) {
        let plugin = feed.plugin;
        tracing::warn!(
            error,
            plugin,
            "the files an app reads could not be compared"
        );
        let noted = sqlx::query(FAILED)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(now)
            .execute(&self.access.db)
            .await;
        if let Err(error) = noted {
            tracing::warn!(%error, "a failed comparison could not be noted");
        }
    }

    async fn advance(
        &self,
        c: &mut PgConnection,
        feed: Feed<'_>,
        (task, now): (Task, i64),
    ) -> CapabilityResult<bool> {
        if !lock(c, feed).await? {
            return Ok(false);
        }
        let state: Option<(Option<i64>, i64, i64)> = sqlx::query_as(STATE)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .fetch_optional(&mut *c)
            .await?;
        let Some((mut sweeping, _, nudged)) = state else {
            return Ok(false);
        };
        let holder = (feed.tenant, feed.plugin);
        let reading = kinds::reading(c, holder, feed.person).await?;
        if reading.state != ReadingState::Given {
            return Ok(false);
        }
        if task == Task::Compare && sweeping.is_none() {
            self.begin_comparison(c, feed, now).await?;
            sweeping = Some(0);
        }
        let wanted = Wanted {
            kinds: reading.kinds,
            with_shared: reading.with_shared,
        };
        let is_walking = walk(c, feed, &wanted, FOLDERS_IN_A_TURN).await?;
        let step = (BATCHES_IN_A_TURN, now);
        let is_busy = is_walking || settle(&self.access, c, feed, step).await?;
        if let (Task::Compare, Some(after), false) = (task, sweeping, is_busy) {
            let step = (after, BATCHES_IN_A_TURN, now);
            sweeping = sweep(&self.access, c, feed, step).await?;
        }
        self.finish_step(c, feed, (is_busy, sweeping, nudged), now)
            .await?;
        let reading_now = kinds::reading(c, holder, feed.person).await?;
        Ok(reading_now.state == ReadingState::Given)
    }

    async fn begin_comparison(
        &self,
        c: &mut PgConnection,
        feed: Feed<'_>,
        now: i64,
    ) -> CapabilityResult<()> {
        relist(c, feed).await?;
        sqlx::query(BEGUN)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(now.saturating_add(COMPARE_EVERY))
            .execute(&mut *c)
            .await?;
        sqlx::query(EXPIRE)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(now.saturating_sub(KEPT_GONE))
            .execute(c)
            .await?;
        Ok(())
    }

    async fn finish_step(
        &self,
        c: &mut PgConnection,
        feed: Feed<'_>,
        (is_busy, sweeping, nudged): (bool, Option<i64>, i64),
        now: i64,
    ) -> CapabilityResult<()> {
        let counter: (Option<i64>, i64, i64) = sqlx::query_as(STATE)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .fetch_one(&mut *c)
            .await?;
        let is_news = !is_busy && counter.1 > nudged;
        if is_news {
            let whose = (feed.tenant, feed.plugin, feed.person);
            emit(c, whose, "reads.changed", now).await?;
        }
        sqlx::query(REACHED)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(if is_busy { 0 } else { now })
            .bind(sweeping)
            .bind(if is_news { counter.1 } else { nudged })
            .execute(c)
            .await?;
        Ok(())
    }
}
