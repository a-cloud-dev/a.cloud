use std::time::{Duration, Instant};

use sqlx::PgConnection;

use crate::files::FileGifts;
use crate::files::kinds;
use crate::files::kinds_feed::refresh;
use crate::files::kinds_walk::{Feed, Wanted, lock};
use acloud_rights::Result as CapabilityResult;

const DUE: &str = include_str!("../../sql/kind_due.sql");
const EMIT: &str = include_str!("../../sql/kind_emit.sql");
const UNASKED: &str = "WITH permitted AS MATERIALIZED (
        SELECT a.plugin_id, kinds_permitted_to(a.plugin_id) AS kinds
        FROM (SELECT DISTINCT plugin_id FROM plugin_kind_grants) a
        WHERE EXISTS (SELECT 1 FROM plugin_component_live_members m
            WHERE m.plugin_id = a.plugin_id)
    )
    DELETE FROM plugin_kind_grants k USING permitted p
    WHERE p.plugin_id = k.plugin_id AND k.given_at IS NOT NULL AND NOT k.kinds && p.kinds
    RETURNING k.tenant, k.plugin_id, k.person_id";
const TOLD: &str = "SELECT told FROM plugin_kind_grants
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND given_at IS NOT NULL";
const NEWEST: &str = "SELECT coalesce(max(seq), 0) FROM plugin_kind_seen
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3)";
const LOOKED: &str = "UPDATE plugin_kind_grants SET look_at = $4, told = $5
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3)";

const MICROS: i64 = 1_000_000;
const RECHECK: i64 = 60 * MICROS;
const FOLDERS_IN_A_TURN: usize = 400;
const TURN: Duration = Duration::from_millis(500);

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
    pub(super) async fn watch_kinds(&self, scope: &str, now: i64) -> bool {
        let mut is_anything_due = match self.end_unasked(now).await {
            Ok(is_ended) => is_ended,
            Err(error) => {
                tracing::warn!(%error, "grants no app asks for could not be ended");
                false
            }
        };
        let due = self.due_feeds(scope, now).await;
        is_anything_due |= !due.is_empty();
        self.look_at_each(due, now).await;
        is_anything_due
    }

    async fn look_at_each(&self, due: Vec<(String, String, i64, i64)>, now: i64) {
        let started = Instant::now();
        for (tenant, plugin, person, _) in due {
            let feed = Feed {
                tenant: &tenant,
                plugin: &plugin,
                person,
            };
            if let Err(error) = self.look(feed, now).await {
                tracing::warn!(%error, %plugin, "the files an app reads could not be compared");
            }
            if started.elapsed() >= TURN {
                return;
            }
        }
    }

    async fn due_feeds(&self, scope: &str, now: i64) -> Vec<(String, String, i64, i64)> {
        sqlx::query_as(DUE)
            .bind(scope)
            .bind(now - RECHECK)
            .fetch_all(&self.access.db)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "the files apps read could not be listed");
                Vec::new()
            })
    }

    async fn end_unasked(&self, now: i64) -> CapabilityResult<bool> {
        let mut tx = self.access.db.begin().await?;
        let ended: Vec<(String, String, i64)> = sqlx::query_as(UNASKED).fetch_all(&mut *tx).await?;
        for (tenant, plugin, person) in &ended {
            let whose = (tenant.as_str(), plugin.as_str(), *person);
            emit(&mut tx, whose, "reading.ended", now).await?;
        }
        tx.commit().await?;
        Ok(!ended.is_empty())
    }

    async fn look(&self, feed: Feed<'_>, now: i64) -> CapabilityResult<()> {
        let mut tx = self.access.db.begin().await?;
        lock(&mut tx, feed).await?;
        let told: Option<i64> = sqlx::query_scalar(TOLD)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .fetch_optional(&mut *tx)
            .await?;
        let Some(told) = told else {
            return Ok(());
        };
        let reading = kinds::reading(&mut tx, (feed.tenant, feed.plugin), feed.person).await?;
        let wanted = Wanted {
            kinds: reading.kinds,
            with_shared: reading.with_shared,
        };
        let is_walking = refresh(&self.access, &mut tx, feed, &wanted, FOLDERS_IN_A_TURN).await?;
        let newest: i64 = sqlx::query_scalar(NEWEST)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .fetch_one(&mut *tx)
            .await?;
        if newest > told && !is_walking {
            let whose = (feed.tenant, feed.plugin, feed.person);
            emit(&mut tx, whose, "reads.changed", now).await?;
        }
        sqlx::query(LOOKED)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(if is_walking { 0 } else { now })
            .bind(if is_walking { told } else { newest })
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
