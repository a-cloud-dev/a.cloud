use super::outbox::{Job, Lane, Op};
use super::{Kind, Search, kind};
use crate::Result;

pub const FAST_BATCH: i64 = 200;
pub const SLOW_BATCH: i64 = 20;
const EMBED_BATCH: i64 = 64;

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
            None => self.run_internal(job.kind, id).await,
        }
    }

    async fn run_kind(&self, found: Kind, op: Op, slow: bool, id: i64) -> Result<()> {
        match found {
            Kind::File => self.run_file(op, slow, id).await,
            Kind::Wiki if op == Op::Subtree => self.expand_wiki_page(id).await,
            Kind::Wiki => self.index_wiki(id).await,
            Kind::Issue => self.index_issue(id).await,
            Kind::Event | Kind::Contact => self.index_object(id, found).await,
            Kind::Mail => self.index_mail(id).await,
            Kind::Chat => self.index_chat(id).await,
            Kind::Person | Kind::Plugin => Ok(()),
        }
    }

    async fn run_internal(&self, code: i16, id: i64) -> Result<()> {
        match code {
            kind::WIKI_SPACE_JOB => self.expand_wiki_space(id).await,
            kind::PROJECT_JOB => self.expand_project(id).await,
            kind::MAILBOX_JOB => self.expand_mailbox(id).await,
            kind::ROOM_JOB => self.purge_room(id).await,
            _ => Ok(()),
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
