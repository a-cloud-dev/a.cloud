use std::sync::PoisonError;
use std::time::{Duration, Instant};

use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

use crate::index::{put, write, write_text};
use crate::outbox::{Job, Lane, MAX_ATTEMPTS, STALE_CLAIM_SECONDS, claim, complete, fail};
use crate::text::storable;
use crate::texts::{keep_text, kept_text};
use crate::{Op, Ref, Search, Source, forget, touch};

const FAST_BATCH: i64 = 200;
const SLOW_BATCH: i64 = 20;
const EMBED_BATCH: i64 = 64;
const LONGEST_REST: Duration = Duration::from_secs(30);
const IS_ANYTHING_WAITING: &str = r#"SELECT
    EXISTS (SELECT 1 FROM search_outbox WHERE claimed_by IS NULL AND run_after <= $1 AND attempts < $2)
    OR EXISTS (SELECT 1 FROM search_outbox WHERE claimed_by IS NOT NULL AND claimed_at < $3)
    OR EXISTS (SELECT 1 FROM settings WHERE key = 'search.backfill' AND value LIKE '%"running":true%')"#;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub done: usize,
    pub failed: usize,
    pub embedded: usize,
}

impl Report {
    const fn and(self, other: Self) -> Self {
        Self {
            done: self.done + other.done,
            failed: self.failed + other.failed,
            embedded: self.embedded + other.embedded,
        }
    }

    pub const fn is_idle(self) -> bool {
        self.done + self.failed + self.embedded == 0
    }
}

impl Search {
    pub async fn work(&self, worker: &str) -> Result<Report> {
        let mut report = Report::default();
        for (lane, batch) in [(Lane::Fast, FAST_BATCH), (Lane::Slow, SLOW_BATCH)] {
            let jobs = {
                let mut c = self.db.connection().await?;
                claim(&mut c, worker, lane, batch).await?
            };
            for job in jobs {
                report = report.and(self.settle(&job).await?);
            }
        }
        let has_stepped = self.backfill_tick().await.unwrap_or_else(|error| {
            tracing::warn!(%error, "the backfill of the search did not go on");
            false
        });
        let embedded = self
            .embed_pending(EMBED_BATCH)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "the meaning of new texts could not be worked out");
                0
            });
        Ok(report.and(Report {
            done: usize::from(has_stepped),
            failed: 0,
            embedded,
        }))
    }

    pub async fn work_if_waiting(&self, worker: &str) -> Result<Report> {
        if self.has_looked_lately() && !self.is_anything_waiting().await? {
            return Ok(Report::default());
        }
        let report = self.work_until_idle(worker).await?;
        *self
            .looked_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        Ok(report)
    }

    pub(crate) async fn work_until_idle(&self, worker: &str) -> Result<Report> {
        let mut total = Report::default();
        loop {
            let step = self.work(worker).await?;
            total = total.and(step);
            if step.is_idle() {
                return Ok(total);
            }
        }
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
            .fetch_one(&mut *self.db.connection().await?)
            .await?)
    }

    async fn settle(&self, job: &Job) -> Result<Report> {
        if let Err(error) = self.run(job).await {
            tracing::warn!(kind = job.kind, id = job.ref_id, %error, "search job failed");
            let mut tx = self.db.begin();
            fail(&mut tx, job, &told(&error)).await?;
            tx.commit().await?;
            return Ok(Report {
                failed: 1,
                ..Report::default()
            });
        }
        complete(&mut *self.db.connection().await?, job).await?;
        Ok(Report {
            done: 1,
            ..Report::default()
        })
    }

    async fn run(&self, job: &Job) -> Result<()> {
        let Some(of) = job.of() else {
            return Ok(());
        };
        if job.op() == Op::Delete {
            let mut tx = self.db.begin();
            forget(&mut tx, &[of]).await?;
            return tx.commit().await;
        }
        let Some(source) = self.sources.of(of.kind).filter(|one| one.is_walked()) else {
            return Ok(());
        };
        match (job.op(), job.is_slow()) {
            (Op::Subtree, _) => self.read_below(source, of).await,
            (_, true) => self.read_text(source, of).await,
            (_, false) => self.read_doc(source, of).await,
        }
    }

    async fn read_doc(&self, source: &dyn Source, of: Ref) -> Result<()> {
        let mut tx = self.db.begin();
        let docs = source.docs(tx.conn().await?, &[of.id]).await?;
        if docs.is_empty() {
            forget(&mut tx, &[of]).await?;
        }
        put(&mut tx, &docs).await?;
        tx.commit().await
    }

    async fn read_below(&self, source: &dyn Source, of: Ref) -> Result<()> {
        let mut tx = self.db.begin();
        let below = source.below(tx.conn().await?, of.id).await?;
        let refs: Vec<Ref> = below.into_iter().map(|id| Ref { id, ..of }).collect();
        touch(&mut tx, &refs, Op::Upsert).await?;
        tx.commit().await?;
        self.read_doc(source, of).await
    }

    async fn read_text(&self, source: &dyn Source, of: Ref) -> Result<()> {
        let Some(key) = self.unread_key(source, of).await? else {
            return Ok(());
        };
        let text = self.text_of(source, of, &key).await?;
        let mut tx = self.db.begin();
        write_text(&mut tx, of, &key, &text.unwrap_or_default()).await?;
        tx.commit().await
    }

    async fn unread_key(&self, source: &dyn Source, of: Ref) -> Result<Option<String>> {
        let mut tx = self.db.begin();
        let docs = source.docs(tx.conn().await?, &[of.id]).await?;
        let mut unread = None;
        match docs.first() {
            Some(doc) => unread = write(&mut tx, doc).await?,
            None => forget(&mut tx, &[of]).await?,
        }
        tx.commit().await?;
        Ok(unread)
    }

    async fn text_of(&self, source: &dyn Source, of: Ref, key: &str) -> Result<Option<String>> {
        let kept = kept_text(&mut *self.db.connection().await?, key).await?;
        if kept.is_some() {
            return Ok(kept);
        }
        let text = source.text(of.id, key).await?.map(storable);
        if let Some(text) = &text {
            keep_text(&mut *self.db.connection().await?, key, text).await?;
        }
        Ok(text)
    }
}

fn told(error: &Error) -> String {
    match error {
        Error::AlreadyExists(_) => "a name is already taken".to_owned(),
        Error::TeamFolderFull(_) => "a team folder is full".to_owned(),
        Error::Invalid { field, .. } => format!("invalid {field}"),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Error, told};

    #[test]
    fn a_kept_reason_carries_no_name_and_no_detail() {
        let named = [
            Error::AlreadyExists("Salaries.xlsx".to_owned()),
            Error::TeamFolderFull("Salaries".to_owned()),
            Error::invalid("name", "Salaries.xlsx cannot be read"),
        ];
        for error in named {
            assert!(!told(&error).contains("Salaries"), "{}", told(&error));
        }
        assert_eq!(told(&Error::Busy), Error::Busy.to_string());
    }
}
