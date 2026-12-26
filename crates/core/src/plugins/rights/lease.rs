use std::sync::Arc;

use arc_swap::ArcSwapOption;
use sqlx::PgPool;
use tokio::sync::oneshot;

use crate::error::Result;
use crate::events::NodeListener;
use crate::transactions::{begin_brief, begin_brief_snapshot};

use super::proof::{Proof, Proven, WITHDRAWN_WITHIN};
use super::snapshot::{Accounts, Snapshot};
use super::{CHANNEL_RIGHTS, HEARTBEAT, LEAVE};

const ANNOUNCE: &str = "WITH current AS (
        SELECT revision FROM plugin_rights_revision FOR SHARE
    ), announced AS (
        INSERT INTO plugin_rights_nodes (node, revision) SELECT $1, $2 FROM current
        ON CONFLICT (node) DO UPDATE SET revision = excluded.revision RETURNING node
    )
    SELECT current.revision FROM current, announced";

pub(super) struct Held {
    pub(super) snapshot: Arc<Snapshot>,
    pub(super) proven: Proven,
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
    pub(super) proof: Proof,
}

impl Keeper {
    fn hold(&self, next: Option<Arc<Held>>) {
        let proven = next.as_ref().map(|held| held.proven);
        self.held.store(next);
        self.proof.show(proven);
    }

    pub(super) async fn run(self, stop: oneshot::Receiver<()>) {
        tokio::select! {
            _ = stop => {}
            () = self.keep_following() => {}
        }
        self.hold(None);
        self.leave_in_time().await;
    }

    async fn keep_following(&self) {
        loop {
            let lost = self.follow().await;
            self.hold(None);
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
        let mut listener = NodeListener::connect(&self.db, &[CHANNEL_RIGHTS]).await?;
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
        let outcome = tokio::time::timeout(WITHDRAWN_WITHIN, self.renew()).await;
        let error = match outcome {
            Ok(Ok(())) => return,
            Ok(Err(error)) => error.to_string(),
            Err(elapsed) => elapsed.to_string(),
        };
        self.hold(None);
        tracing::warn!(%error, "cannot renew the lease on the plugin rights");
    }

    async fn renew(&self) -> Result<()> {
        let held = self.held.load_full();
        let installed = held.as_ref().map(|held| held.snapshot.revision);
        let proven = Proven::asked_now();
        let current = self.announce(installed.unwrap_or(0)).await?;
        let snapshot = match held {
            Some(held) if held.snapshot.revision == current => held.snapshot.clone(),
            _ => Arc::new(self.load().await?),
        };
        let revision = snapshot.revision;
        let next = Some(Arc::new(Held {
            snapshot,
            proven: proven(revision),
        }));
        if installed == Some(revision) {
            self.hold(next);
            return Ok(());
        }
        self.confirm(revision, next).await
    }

    async fn confirm(&self, revision: i64, next: Option<Arc<Held>>) -> Result<()> {
        let mut tx = begin_brief(&self.db).await?;
        let confirmed = sqlx::query("UPDATE plugin_rights_nodes SET revision = $2 WHERE node = $1")
            .bind(&self.node)
            .bind(revision)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if confirmed == 1 {
            self.hold(next);
        }
        tx.commit().await?;
        Ok(())
    }

    async fn announce(&self, installed: i64) -> Result<i64> {
        let mut tx = begin_brief(&self.db).await?;
        let current = sqlx::query_scalar(ANNOUNCE)
            .bind(&self.node)
            .bind(installed)
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(current)
    }

    async fn load(&self) -> Result<Snapshot> {
        let mut tx = begin_brief_snapshot(&self.db).await?;
        let snapshot = Snapshot::read(&mut tx, Accounts::All).await?;
        tx.commit().await?;
        Ok(snapshot)
    }

    async fn leave(&self) -> Result<()> {
        sqlx::query("DELETE FROM plugin_rights_nodes WHERE node = $1")
            .bind(&self.node)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
