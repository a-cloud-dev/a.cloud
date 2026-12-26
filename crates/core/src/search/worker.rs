use std::sync::PoisonError;
use std::time::{Duration, Instant};

use super::outbox::{Job, Lane, MAX_ATTEMPTS, Op, STALE_CLAIM_SECONDS};
use super::{Kind, Search};
use crate::Result;
use crate::secret::unix_now;

pub const FAST_BATCH: i64 = 200;
pub const SLOW_BATCH: i64 = 20;
const EMBED_BATCH: i64 = 64;
const LONGEST_REST: Duration = Duration::from_secs(30);
const IS_ANYTHING_WAITING: &str = r#"SELECT
    EXISTS (SELECT 1 FROM search_outbox WHERE claimed_by IS NULL AND run_after <= $1 AND attempts < $2)
    OR EXISTS (SELECT 1 FROM search_outbox WHERE claimed_by IS NOT NULL AND claimed_at < $3)
    OR EXISTS (SELECT 1 FROM settings WHERE key = 'search.backfill' AND value LIKE '%"running":true%')"#;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkReport {
    pub done: usize,
    pub failed: usize,
    pub embedded: usize,
}

fn op_of(code: i16) -> Op {
    match code {
        2 => Op::Delete,
        3 => Op::Subtree,
        _ => Op::Upsert,
    }
}

impl Search {
    pub async fn work(&self, worker: &str) -> Result<WorkReport> {
        let mut report = WorkReport::default();
        for (lane, batch) in [(Lane::Fast, FAST_BATCH), (Lane::Slow, SLOW_BATCH)] {
            for job in self.claim(worker, lane, batch).await? {
                match self.run(&job).await {
                    Ok(()) => {
                        self.complete(&job).await?;
                        report.done += 1;
                    }
                    Err(error) => {
                        tracing::warn!(kind = job.kind, id = job.ref_id, %error, "search job failed");
                        self.fail(&job, &error.to_string()).await?;
                        report.failed += 1;
                    }
                }
            }
        }
        let stepped = self.backfill_tick().await.unwrap_or(false);
        report.done += usize::from(stepped);
        report.embedded = self.embed_pending(EMBED_BATCH).await.unwrap_or(0);
        Ok(report)
    }

    pub async fn work_if_waiting(&self, worker: &str) -> Result<WorkReport> {
        if self.has_looked_lately() && !self.is_anything_waiting().await? {
            return Ok(WorkReport::default());
        }
        let report = self.work_until_idle(worker).await?;
        *self
            .looked_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        Ok(report)
    }

    fn has_looked_lately(&self) -> bool {
        self.looked_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some_and(|at| at.elapsed() < LONGEST_REST)
    }

    async fn is_anything_waiting(&self) -> Result<bool> {
        let now = unix_now();
        Ok(sqlx::query_scalar(IS_ANYTHING_WAITING)
            .bind(now)
            .bind(MAX_ATTEMPTS)
            .bind(now - STALE_CLAIM_SECONDS)
            .fetch_one(&self.db)
            .await?)
    }

    pub async fn work_until_idle(&self, worker: &str) -> Result<WorkReport> {
        let mut total = WorkReport::default();
        loop {
            let step = self.work(worker).await?;
            total.done += step.done;
            total.failed += step.failed;
            total.embedded += step.embedded;
            if step.done + step.failed + step.embedded == 0 {
                return Ok(total);
            }
        }
    }

    async fn run(&self, job: &Job) -> Result<()> {
        let (op, id) = (op_of(job.op), job.ref_id);
        let slow = job.lane == Lane::Slow as i16;
        match Kind::from_code(job.kind) {
            Some(found) if op == Op::Delete => self.drop_doc(found, id).await,
            Some(found) => self.run_kind(found, op, slow, id).await,
            None => Ok(()),
        }
    }

    async fn run_kind(&self, found: Kind, op: Op, slow: bool, id: i64) -> Result<()> {
        match found {
            Kind::File => self.run_file(op, slow, id).await,
            Kind::Person | Kind::Plugin => Ok(()),
        }
    }

    async fn run_file(&self, op: Op, slow: bool, id: i64) -> Result<()> {
        match (op, slow) {
            (Op::Subtree, _) => self.expand_files(id).await,
            (_, true) => self.index_file_content(id).await,
            (_, false) => self.index_file(id).await,
        }
    }
}

#[cfg(feature = "testing")]
impl Search {
    pub async fn index_now(&self) -> Result<WorkReport> {
        let mut total = WorkReport::default();
        for _ in 0..2 {
            sqlx::query("UPDATE search_outbox SET run_after = 0")
                .execute(&self.db)
                .await?;
            let step = self.work_until_idle("test").await?;
            total.done += step.done;
            total.failed += step.failed;
            total.embedded += step.embedded;
        }
        Ok(total)
    }
}
