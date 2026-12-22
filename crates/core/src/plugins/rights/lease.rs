use std::sync::Arc;
use std::time::{Instant, SystemTime};

use arc_swap::ArcSwapOption;
use sqlx::PgPool;
use sqlx::postgres::PgListener;
use tokio::sync::oneshot;

use crate::error::Result;
use crate::transactions::begin;

use super::snapshot::{Accounts, Snapshot};
use super::{HEARTBEAT, LEASE, LEAVE, TRUSTED};

const CHANNEL: &str = "acloud_plugin_rights";
const ANNOUNCE: &str = "WITH current AS (
        SELECT revision FROM plugin_rights_revision FOR SHARE
    ), announced AS (
        INSERT INTO plugin_rights_nodes (node, revision) SELECT $1, $2 FROM current
        ON CONFLICT (node) DO UPDATE SET revision = excluded.revision RETURNING node
    )
    SELECT current.revision FROM current, announced";

pub(super) struct Held {
    pub(super) snapshot: Arc<Snapshot>,
    since: Instant,
    since_wall: SystemTime,
}

impl Held {
    pub(super) fn is_current(&self) -> bool {
        self.since.elapsed() < TRUSTED
            && self
                .since_wall
                .elapsed()
                .is_ok_and(|passed| passed < TRUSTED)
    }
}

fn report(lost: Result<()>) {
    match lost {
        Ok(()) => tracing::warn!("the plugin rights channel was lost"),
        Err(error) => tracing::warn!(%error, "cannot follow the plugin rights"),
    }
}

pub(super) struct Keeper {
    pub(super) db: PgPool,
    pub(super) node: String,
    pub(super) held: Arc<ArcSwapOption<Held>>,
}

impl Keeper {
    pub(super) async fn run(self, stop: oneshot::Receiver<()>) {
        tokio::select! {
            _ = stop => {}
            () = self.keep_following() => {}
        }
        self.held.store(None);
        self.leave_in_time().await;
    }

    async fn keep_following(&self) {
        loop {
            let lost = self.follow().await;
            self.held.store(None);
            report(lost);
            tokio::time::sleep(HEARTBEAT).await;
        }
    }

    async fn leave_in_time(&self) {
        let error = match tokio::time::timeout(LEAVE, self.leave()).await {
            Ok(Ok(())) => return,
            Ok(Err(error)) => error.to_string(),
            Err(elapsed) => elapsed.to_string(),
        };
        tracing::warn!(%error, "cannot remove the rights node");
    }

    async fn follow(&self) -> Result<()> {
        let mut listener = PgListener::connect_with(&self.db).await?;
        listener.listen(CHANNEL).await?;
        loop {
            let changed = listener.try_recv();
            tokio::pin!(changed);
            let notified = loop {
                self.renew_in_time().await;
                tokio::select! {
                    notified = &mut changed => break notified?,
                    () = tokio::time::sleep(HEARTBEAT) => {}
                }
            };
            if notified.is_none() {
                return Ok(());
            }
        }
    }

    async fn renew_in_time(&self) {
        let outcome = tokio::time::timeout(LEASE, self.renew()).await;
        let error = match outcome {
            Ok(Ok(())) => return,
            Ok(Err(error)) => error.to_string(),
            Err(elapsed) => elapsed.to_string(),
        };
        self.held.store(None);
        tracing::warn!(%error, "cannot renew the lease on the plugin rights");
    }

    async fn renew(&self) -> Result<()> {
        let held = self.held.load_full();
        let installed = held.as_ref().map(|held| held.snapshot.revision);
        let (since, since_wall) = (Instant::now(), SystemTime::now());
        let current = self.announce(installed.unwrap_or(0)).await?;
        let snapshot = match held {
            Some(held) if held.snapshot.revision == current => held.snapshot.clone(),
            _ => Arc::new(Snapshot::load(&self.db, Accounts::All).await?),
        };
        let revision = snapshot.revision;
        let next = Some(Arc::new(Held {
            snapshot,
            since,
            since_wall,
        }));
        if installed == Some(revision) {
            self.held.store(next);
            return Ok(());
        }
        self.confirm(revision, next).await
    }

    async fn confirm(&self, revision: i64, next: Option<Arc<Held>>) -> Result<()> {
        let mut tx = begin(&self.db).await?;
        let confirmed = sqlx::query("UPDATE plugin_rights_nodes SET revision = $2 WHERE node = $1")
            .bind(&self.node)
            .bind(revision)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if confirmed == 1 {
            self.held.store(next);
        }
        tx.commit().await?;
        Ok(())
    }

    async fn announce(&self, installed: i64) -> Result<i64> {
        Ok(sqlx::query_scalar(ANNOUNCE)
            .bind(&self.node)
            .bind(installed)
            .fetch_one(&self.db)
            .await?)
    }

    async fn leave(&self) -> Result<()> {
        sqlx::query("DELETE FROM plugin_rights_nodes WHERE node = $1")
            .bind(&self.node)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
