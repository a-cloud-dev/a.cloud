use std::sync::LazyLock;

use sqlx::PgConnection;

use super::changes::{Change, Watch, publish};
use crate::capabilities::{Capabilities, CapabilityResult};

const LISTENING: &str = include_str!("../../../sql/plugins/file_watch_listening.sql");
const DUE: &str = include_str!("../../../sql/plugins/file_watch_due.sql");
static DUE_ROOTS: LazyLock<String> = LazyLock::new(|| DUE.replace("{{listening}}", LISTENING));
static HEARD: LazyLock<String> = LazyLock::new(|| {
    format!(
        "SELECT EXISTS (SELECT 1 FROM ({LISTENING}) AS heard
            WHERE (heard.tenant, heard.plugin_id, heard.root_id) = ($2, $3, $4))"
    )
});
const LOCK: &str = "SELECT pg_try_advisory_xact_lock(hashtextextended($1, 0))";
const STATE: &str = "SELECT is_gone, is_dir FROM plugin_file_seen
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

#[derive(Clone, Copy)]
enum Holding {
    Nothing,
    Unheard,
    Lost,
    Reachable { is_dir: bool },
}

impl Capabilities {
    pub(crate) async fn watch_files(&self, scope: &str, now: i64) -> CapabilityResult<()> {
        if self.files.is_none() {
            return Ok(());
        }
        let due: Vec<(String, String, i64)> = sqlx::query_as(DUE_ROOTS.as_str())
            .bind(scope)
            .bind(now - RECHECK)
            .fetch_all(&self.db)
            .await?;
        for (tenant, plugin, root) in due {
            let watch = Watch {
                scope,
                tenant: &tenant,
                plugin: &plugin,
                root,
            };
            self.watch_root(watch, now).await?;
        }
        Ok(())
    }

    pub(super) async fn watch_root(&self, watch: Watch<'_>, now: i64) -> CapabilityResult<()> {
        let holding = self.holding(watch).await?;
        let mut tx = self.db.begin().await?;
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
        let state: Option<(bool, bool)> = watch.bound(STATE).fetch_optional_as(&mut tx).await?;
        settle(&mut tx, watch, (holding, state), now).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn holding(&self, watch: Watch<'_>) -> CapabilityResult<Holding> {
        let givers: Vec<i64> = sqlx::query_scalar(GIVERS)
            .bind(watch.tenant)
            .bind(watch.plugin)
            .bind(watch.root)
            .fetch_all(&self.db)
            .await?;
        if givers.is_empty() {
            return Ok(Holding::Nothing);
        }
        if !self.is_listened_to(watch).await? {
            return Ok(Holding::Unheard);
        }
        for person in givers {
            if let Some(entry) = self.seen(person, watch.root).await?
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
            .fetch_one(&self.db)
            .await?)
    }
}

async fn settle(
    tx: &mut PgConnection,
    watch: Watch<'_>,
    (holding, state): (Holding, Option<(bool, bool)>),
    now: i64,
) -> CapabilityResult<()> {
    let is_told = state.is_some_and(|(is_gone, _)| !is_gone);
    let was_dir = state.is_some_and(|(_, is_dir)| is_dir);
    match holding {
        Holding::Nothing | Holding::Unheard => {
            if matches!(holding, Holding::Nothing) && is_told {
                publish(tx, watch, Change::Gone(watch.root, was_dir), now).await?;
            }
            watch.bound(FORGET).execute(tx).await?;
        }
        Holding::Lost => {
            if is_told {
                publish(tx, watch, Change::Gone(watch.root, was_dir), now).await?;
            }
            watch.bound(LEAVE).then(now).execute(tx).await?;
        }
        Holding::Reachable { is_dir } => {
            let is_back = state.is_some_and(|(is_gone, _)| is_gone);
            let notify = state.is_some() && !is_back;
            super::changes::follow(tx, watch, notify, now).await?;
            if is_back {
                publish(tx, watch, Change::Written(watch.root, is_dir), now).await?;
            }
            watch.bound(CHECKED).then(now).execute(tx).await?;
        }
    }
    Ok(())
}
