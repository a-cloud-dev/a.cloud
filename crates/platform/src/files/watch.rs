use std::sync::LazyLock;

use sqlx::PgConnection;

use crate::files::FileGifts;
use crate::files::changes::{Change, Seen, Watch, first_walk, follow, publish};
use acloud_rights::Result as CapabilityResult;

const LISTENING: &str = include_str!("../../sql/file_watch_listening.sql");
const DUE: &str = include_str!("../../sql/file_watch_due.sql");
pub(super) const CHOOSE: &str = include_str!("../../sql/file_watch_choose.sql");
const POSTPONE: &str = include_str!("../../sql/file_watch_postpone.sql");
static DUE_ROOTS: LazyLock<String> = LazyLock::new(|| DUE.replace("{{listening}}", LISTENING));
static HEARD: LazyLock<String> = LazyLock::new(|| {
    format!(
        "SELECT EXISTS (SELECT 1 FROM ({LISTENING}) AS heard
            WHERE (heard.tenant, heard.plugin_id, heard.root_id) = ($2, $3, $4))"
    )
});
const LOCK: &str = "SELECT pg_try_advisory_xact_lock(hashtextextended($1, 0))";
const STATE: &str = "SELECT is_gone, is_dir, CASE WHEN NOT is_walked THEN etag END
    FROM plugin_file_seen
    WHERE (scope, tenant, plugin_id, root_id, node_id) = ($1, $2, $3, $4, $4)";
const GIVERS: &str = "SELECT g.person_id FROM plugin_file_grants g
    JOIN users u ON u.id = g.person_id AND NOT u.is_disabled
    WHERE g.tenant = $1 AND g.plugin_id = $2 AND g.node_id = $3";
const FORGET: &str = "DELETE FROM plugin_file_seen
    WHERE (scope, tenant, plugin_id, root_id) = ($1, $2, $3, $4)";
const LEAVE: &str = "WITH children AS (
        DELETE FROM plugin_file_seen
        WHERE (scope, tenant, plugin_id, root_id) = ($1, $2, $3, $4) AND node_id <> $4)
    UPDATE plugin_file_seen SET is_gone = true, checked_at = $5
    WHERE (scope, tenant, plugin_id, root_id, node_id) = ($1, $2, $3, $4, $4)";
const CHECKED: &str = "UPDATE plugin_file_seen SET checked_at = $5
    WHERE (scope, tenant, plugin_id, root_id, node_id) = ($1, $2, $3, $4, $4)";

const MICROS: i64 = 1_000_000;
const RECHECK: i64 = 60 * MICROS;
const AFTER_A_FAILURE: i64 = 10 * 60 * MICROS;

#[derive(Clone, Copy)]
enum Holding {
    Nothing,
    Unheard,
    Lost,
    Reachable { is_dir: bool },
}

impl FileGifts {
    pub(crate) async fn watch(&self, scope: &str, now: i64) -> bool {
        let is_kind_due = self.watch_kinds(scope, now).await;
        let due = self.due_roots(scope, now).await;
        let is_anything_due = is_kind_due || !due.is_empty();
        for (tenant, plugin, root) in due {
            let watch = Watch {
                scope,
                tenant: &tenant,
                plugin: &plugin,
                root,
            };
            if let Err(error) = self.watch_root(watch, now).await {
                tracing::warn!(%error, %plugin, root, "a given folder could not be read");
                self.postpone(watch, now + AFTER_A_FAILURE).await;
            }
        }
        is_anything_due
    }

    async fn due_roots(&self, scope: &str, now: i64) -> Vec<(String, String, i64)> {
        sqlx::query_as(DUE_ROOTS.as_str())
            .bind(scope)
            .bind(now - RECHECK)
            .bind(now)
            .fetch_all(&self.access.db)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "the given folders could not be listed");
                Vec::new()
            })
    }

    async fn postpone(&self, watch: Watch<'_>, until: i64) {
        let postponed = sqlx::query(POSTPONE)
            .bind(watch.scope)
            .bind(watch.tenant)
            .bind(watch.plugin)
            .bind(watch.root)
            .bind(until)
            .execute(&self.access.db)
            .await;
        if let Err(error) = postponed {
            tracing::warn!(%error, plugin = watch.plugin, root = watch.root, "a given folder could not be put off");
        }
    }

    async fn watch_root(&self, watch: Watch<'_>, now: i64) -> CapabilityResult<()> {
        let holding = self.holding(watch).await?;
        let mut tx = self.access.db.begin().await?;
        let name = format!(
            "file-watch:{}:{}:{}",
            watch.tenant, watch.plugin, watch.root
        );
        let is_mine: bool = sqlx::query_scalar(LOCK)
            .bind(name)
            .fetch_one(&mut *tx)
            .await?;
        if !is_mine {
            return Ok(());
        }
        let state = watch.bound(STATE).fetch_state(&mut tx).await?;
        settle(&mut tx, watch, (holding, state), now).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn holding(&self, watch: Watch<'_>) -> CapabilityResult<Holding> {
        let givers: Vec<i64> = sqlx::query_scalar(GIVERS)
            .bind(watch.tenant)
            .bind(watch.plugin)
            .bind(watch.root)
            .fetch_all(&self.access.db)
            .await?;
        if givers.is_empty() {
            return Ok(Holding::Nothing);
        }
        if !self.is_listened_to(watch).await? {
            return Ok(Holding::Unheard);
        }
        for person in givers {
            if let Some(entry) = self.access.seen(person, &[watch.root]).await?.first()
                && entry.node.trashed_at.is_none()
            {
                let is_dir = entry.node.is_dir;
                return Ok(Holding::Reachable { is_dir });
            }
        }
        Ok(Holding::Lost)
    }

    async fn is_listened_to(&self, watch: Watch<'_>) -> CapabilityResult<bool> {
        Ok(sqlx::query_scalar(HEARD.as_str())
            .bind(watch.scope)
            .bind(watch.tenant)
            .bind(watch.plugin)
            .bind(watch.root)
            .fetch_one(&self.access.db)
            .await?)
    }
}

async fn settle(
    tx: &mut PgConnection,
    watch: Watch<'_>,
    (holding, state): (Holding, Option<Seen>),
    now: i64,
) -> CapabilityResult<()> {
    let told = state.as_ref().filter(|seen| !seen.is_gone);
    let gone = told.map(|seen| Change::Gone(watch.root, seen.is_dir));
    match holding {
        Holding::Nothing | Holding::Unheard => {
            if let (Holding::Nothing, Some(gone)) = (holding, gone) {
                publish(tx, watch, gone, now).await?;
            }
            watch.bound(FORGET).execute(tx).await?;
        }
        Holding::Lost => {
            if let Some(gone) = gone {
                publish(tx, watch, gone, now).await?;
            }
            watch.bound(LEAVE).then(now).execute(tx).await?;
        }
        Holding::Reachable { is_dir } => {
            reachable(tx, watch, (is_dir, state), now).await?;
            watch.bound(CHECKED).then(now).execute(tx).await?;
        }
    }
    Ok(())
}

async fn reachable(
    tx: &mut PgConnection,
    watch: Watch<'_>,
    (is_dir, state): (bool, Option<Seen>),
    now: i64,
) -> CapabilityResult<()> {
    if let Some(chosen) = state
        .as_ref()
        .and_then(|seen| seen.unwalked_etag.as_deref())
    {
        return first_walk(tx, watch, chosen, now).await;
    }
    let is_back = state.as_ref().is_some_and(|seen| seen.is_gone);
    follow(tx, watch, state.is_some() && !is_back, now).await?;
    if is_back {
        publish(tx, watch, Change::Written(watch.root, is_dir), now).await?;
    }
    Ok(())
}
