use std::time::{Duration, Instant};

use crate::error::Result;

use super::super::Plugins;
use super::LEASE;

const POLL: Duration = Duration::from_millis(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settlement {
    pub lapsed: usize,
}

impl Plugins {
    pub async fn settle_rights(&self) -> Result<Settlement> {
        let started = Instant::now();
        let outcome = self.settle_from(started).await;
        if outcome.is_err() {
            tokio::time::sleep(LEASE.saturating_sub(started.elapsed())).await;
        }
        outcome
    }

    async fn settle_from(&self, started: Instant) -> Result<Settlement> {
        let (target, behind): (i64, Vec<String>) = sqlx::query_as(
            "SELECT r.revision, ARRAY(SELECT node FROM plugin_rights_nodes n
                 WHERE n.revision < r.revision) FROM plugin_rights_revision r",
        )
        .fetch_one(&self.db)
        .await?;
        let mut waiting = behind;
        while !waiting.is_empty() && started.elapsed() < LEASE {
            tokio::time::sleep(POLL).await;
            waiting = sqlx::query_scalar(
                "SELECT node FROM plugin_rights_nodes WHERE node = ANY($1) AND revision < $2",
            )
            .bind(&waiting)
            .bind(target)
            .fetch_all(&self.db)
            .await?;
        }
        let lapsed = waiting.len();
        if lapsed > 0 {
            sqlx::query(
                "DELETE FROM plugin_rights_nodes WHERE node IN (
                     SELECT node FROM plugin_rights_nodes
                     WHERE node = ANY($1) AND revision < $2 FOR UPDATE SKIP LOCKED)",
            )
            .bind(&waiting)
            .bind(target)
            .execute(&self.db)
            .await?;
        }
        Ok(Settlement { lapsed })
    }
}
