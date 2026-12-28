use std::sync::Arc;

use arc_swap::ArcSwapOption;
use async_trait::async_trait;
use sqlx::{PgConnection, PgPool};
use tokio::sync::{Mutex, oneshot};
use tokio::task::JoinHandle;

use crate::Result;
use crate::listener::NodeListener;
use crate::secret::random_token;
use crate::transactions::{begin_brief, begin_brief_snapshot};

use super::proof::{Proof, Proven, WITHDRAWN_WITHIN};
use super::{CHANNEL_RIGHTS, HEARTBEAT, LEAVE, NODE_ID_BYTES};

const ANNOUNCE: &str = "WITH current AS (
        SELECT revision FROM plugin_rights_revision FOR SHARE
    ), announced AS (
        INSERT INTO plugin_rights_nodes (node, revision) SELECT $1, $2 FROM current
        ON CONFLICT (node) DO UPDATE SET revision = excluded.revision RETURNING node
    )
    SELECT current.revision FROM current, announced";

#[async_trait]
pub trait Load: Send + Sync + 'static {
    type Snapshot: Send + Sync + 'static;

    async fn load(&self, c: &mut PgConnection) -> Result<(i64, Self::Snapshot)>;
}

struct Held<S> {
    revision: i64,
    snapshot: Arc<S>,
    proven: Proven,
}

pub struct Shown<S>(Arc<ArcSwapOption<Held<S>>>);

impl<S> Default for Shown<S> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<S> Clone for Shown<S> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<S> Shown<S> {
    #[must_use]
    pub fn revision(&self) -> Option<i64> {
        let held = self.0.load();
        held.as_ref()
            .filter(|held| held.proven.is_current())
            .map(|held| held.proven.revision)
    }

    pub fn answer<T>(&self, ask: impl FnOnce(&S) -> Option<T>) -> Option<T> {
        let held = self.0.load();
        let held = held.as_ref().filter(|held| held.proven.is_current())?;
        ask(&held.snapshot).filter(|_| held.proven.is_current())
    }
}

pub struct Lease {
    kept: Mutex<Option<(oneshot::Sender<()>, JoinHandle<()>)>>,
}

impl Lease {
    pub fn follow<L: Load>(db: PgPool, proof: Proof, shown: Shown<L::Snapshot>, loader: L) -> Self {
        let (stop, stopped) = oneshot::channel();
        let keeper = Keeper {
            db,
            node: random_token(NODE_ID_BYTES),
            held: shown.0,
            proof,
            loader,
        };
        let keeping = tokio::spawn(keeper.run(stopped));
        Self {
            kept: Mutex::new(Some((stop, keeping))),
        }
    }

    pub async fn end(&self) {
        let Some((stop, keeping)) = self.kept.lock().await.take() else {
            return;
        };
        drop(stop);
        if let Err(error) = keeping.await {
            tracing::warn!(%error, "the lease on the plugin rights did not end by itself");
        }
    }
}

fn report(lost: Result<()>) {
    match lost {
        Ok(()) => tracing::warn!("the plugin rights channel was lost"),
        Err(error) => tracing::warn!(%error, "cannot follow the plugin rights"),
    }
}

struct Keeper<L: Load> {
    db: PgPool,
    node: String,
    held: Arc<ArcSwapOption<Held<L::Snapshot>>>,
    proof: Proof,
    loader: L,
}

impl<L: Load> Keeper<L> {
    fn hold(&self, next: Option<Arc<Held<L::Snapshot>>>) {
        let proven = next.as_ref().map(|held| held.proven);
        self.held.store(next);
        self.proof.show(proven);
    }

    async fn run(self, stop: oneshot::Receiver<()>) {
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
        let installed = held.as_ref().map(|held| held.revision);
        let proven = Proven::asked_now();
        let current = self.announce(installed.unwrap_or(0)).await?;
        let (revision, snapshot) = match held {
            Some(held) if held.revision == current => (current, held.snapshot.clone()),
            _ => self.load().await?,
        };
        let next = Some(Arc::new(Held {
            revision,
            snapshot,
            proven: proven(revision),
        }));
        if installed == Some(revision) {
            self.hold(next);
            return Ok(());
        }
        self.confirm(revision, next).await
    }

    async fn confirm(&self, revision: i64, next: Option<Arc<Held<L::Snapshot>>>) -> Result<()> {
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

    async fn load(&self) -> Result<(i64, Arc<L::Snapshot>)> {
        let mut tx = begin_brief_snapshot(&self.db).await?;
        let (revision, snapshot) = self.loader.load(&mut tx).await?;
        tx.commit().await?;
        Ok((revision, Arc::new(snapshot)))
    }

    async fn leave(&self) -> Result<()> {
        sqlx::query("DELETE FROM plugin_rights_nodes WHERE node = $1")
            .bind(&self.node)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const ALL_OF_IT: Duration = Duration::from_secs(3);
    const NEARLY_ALL_OF_IT: Duration = Duration::from_millis(2900);
    const A_LONG_QUESTION: Duration = Duration::from_millis(200);

    fn shown_before(age: Duration) -> Shown<&'static str> {
        let shown = Shown::default();
        shown.0.store(Some(Arc::new(Held {
            revision: 1,
            snapshot: Arc::new("allowed"),
            proven: Proven::before(age),
        })));
        shown
    }

    #[test]
    fn what_was_last_known_answers_nothing_when_its_proof_ran_out() {
        let (fresh, old) = (shown_before(Duration::ZERO), shown_before(ALL_OF_IT));

        assert_eq!(fresh.answer(|known| Some(*known)), Some("allowed"));
        assert_eq!(old.answer(|known| Some(*known)), None);
        assert_eq!(old.revision(), None);
    }

    #[test]
    fn an_answer_whose_proof_ran_out_while_it_was_found_does_not_count() {
        let shown = shown_before(NEARLY_ALL_OF_IT);

        let answer = shown.answer(|known| {
            std::thread::sleep(A_LONG_QUESTION);
            Some(*known)
        });

        assert_eq!(answer, None);
    }
}
