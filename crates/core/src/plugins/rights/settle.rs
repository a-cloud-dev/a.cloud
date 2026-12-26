use std::time::Duration;

use tokio::time::Instant;

use crate::error::Result;
use crate::transactions::begin_brief;

use super::super::Plugins;
use super::proof::WITHDRAWN_WITHIN;
use super::raise::Raise;

const POLL: Duration = Duration::from_millis(5);
const BEHIND: &str = "SELECT node FROM plugin_rights_nodes WHERE revision < $1";
const FORGET_BEHIND: &str = "DELETE FROM plugin_rights_nodes WHERE node IN (
    SELECT node FROM plugin_rights_nodes WHERE revision < $1 FOR UPDATE SKIP LOCKED)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settlement {
    Confirmed,
    RanOut,
}

impl Plugins {
    pub async fn settle_rights(&self, raise: Raise) -> Settlement {
        let ends = Instant::from_std(raise.at + WITHDRAWN_WITHIN);
        match tokio::time::timeout_at(ends, self.confirmed(raise.revision)).await {
            Ok(Ok(())) => return Settlement::Confirmed,
            Ok(Err(error)) => {
                tracing::warn!(%error, "cannot ask whether all servers know the changed rights");
                tokio::time::sleep_until(ends).await;
            }
            Err(_) => {}
        }
        let plugins = self.clone();
        tokio::spawn(async move { plugins.drop_silent(raise.revision).await });
        Settlement::RanOut
    }

    #[cfg(feature = "testing")]
    pub async fn settle_newest(&self) -> Result<Settlement> {
        let revision = sqlx::query_scalar("SELECT revision FROM plugin_rights_revision")
            .fetch_one(&self.db)
            .await?;
        let at = std::time::Instant::now();
        Ok(self.settle_rights(Raise { revision, at }).await)
    }

    async fn confirmed(&self, revision: i64) -> Result<()> {
        loop {
            let behind: Vec<String> = self.behind(revision).await?;
            if behind.is_empty() {
                return Ok(());
            }
            tokio::time::sleep(POLL).await;
        }
    }

    async fn behind(&self, revision: i64) -> Result<Vec<String>> {
        let mut tx = begin_brief(&self.db).await?;
        let behind = sqlx::query_scalar(BEHIND)
            .bind(revision)
            .fetch_all(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(behind)
    }

    async fn drop_silent(&self, revision: i64) {
        let dropped = tokio::time::timeout(WITHDRAWN_WITHIN, self.forget_behind(revision)).await;
        let is_forgotten = dropped.is_ok_and(|outcome| outcome.is_ok());
        tracing::warn!(is_forgotten, "a server did not confirm the changed rights");
    }

    async fn forget_behind(&self, revision: i64) -> Result<()> {
        let mut tx = begin_brief(&self.db).await?;
        sqlx::query(FORGET_BEHIND)
            .bind(revision)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
