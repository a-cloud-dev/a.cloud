use acloud_base::secret::unix_now;
use acloud_base::{Result, Tx, set_settings, settings};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use crate::{Op, Ref, Search, Sources, backlog, touch};

pub const BATCH: u16 = 1000;
pub const MAX_PENDING: i64 = 5000;
const KEY: &str = "search.backfill";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    source: usize,
    last: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub queued: i64,
    pub source: &'static str,
    pub next: Option<Cursor>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub running: bool,
    pub queued: i64,
    pub total: i64,
    pub source: String,
    pub started_at: i64,
    pub finished_at: i64,
    cursor: Cursor,
}

fn label(sources: &Sources, at: Cursor) -> &'static str {
    let walked = sources.walked();
    walked
        .get(at.source)
        .map_or("", |source| source.kind().plural())
}

pub async fn progress(c: &mut PgConnection) -> Result<Progress> {
    let stored = settings(c, &[KEY]).await?;
    let Some(text) = stored.get(KEY) else {
        return Ok(Progress::default());
    };
    Ok(serde_json::from_str(text).unwrap_or_else(|error| {
        tracing::warn!(%error, "the progress of the backfill cannot be read and starts anew");
        Progress::default()
    }))
}

async fn save(tx: &mut Tx, progress: &Progress) -> Result<()> {
    let text = serde_json::to_string(progress).map_err(std::io::Error::from)?;
    set_settings(tx, &[(KEY, Some(&text))]).await
}

pub async fn start_backfill(tx: &mut Tx, sources: &Sources) -> Result<Progress> {
    let current = progress(tx.conn().await?).await?;
    if current.running {
        return Ok(current);
    }
    let mut total = 0;
    for source in sources.walked() {
        total += source.count(tx.conn().await?).await?;
    }
    let started = Progress {
        running: true,
        total,
        source: label(sources, Cursor::default()).to_owned(),
        started_at: unix_now(),
        ..Progress::default()
    };
    save(tx, &started).await?;
    Ok(started)
}

impl Search {
    pub async fn backfill_step(&self, at: Cursor, batch: u16) -> Result<Step> {
        let mut tx = self.db.begin();
        let step = self.step_in(&mut tx, at, batch).await?;
        tx.commit().await?;
        Ok(step)
    }

    async fn step_in(&self, tx: &mut Tx, at: Cursor, batch: u16) -> Result<Step> {
        let walked = self.sources.walked();
        let Some(source) = walked.get(at.source) else {
            return Ok(Step {
                queued: 0,
                source: "",
                next: None,
            });
        };
        let ids = source.after(tx.conn().await?, at.last, batch).await?;
        let kind = source.kind();
        let refs: Vec<Ref> = ids.iter().map(|id| Ref { kind, id: *id }).collect();
        touch(tx, &refs, Op::Upsert).await?;
        let next = match ids.last() {
            Some(last) if ids.len() >= usize::from(batch) => Cursor {
                source: at.source,
                last: *last,
            },
            _ => Cursor {
                source: at.source + 1,
                last: 0,
            },
        };
        Ok(Step {
            queued: i64::try_from(ids.len()).unwrap_or(i64::MAX),
            source: kind.plural(),
            next: (next.source < walked.len()).then_some(next),
        })
    }

    pub(crate) async fn backfill_tick(&self) -> Result<bool> {
        let mut tx = self.db.begin();
        let current = progress(tx.conn().await?).await?;
        if !current.running || backlog(tx.conn().await?).await?.pending > MAX_PENDING {
            return Ok(false);
        }
        let step = self.step_in(&mut tx, current.cursor, BATCH).await?;
        let queued = current.queued + step.queued;
        let gone_on = match step.next {
            Some(next) => Progress {
                queued,
                source: label(&self.sources, next).to_owned(),
                cursor: next,
                ..current
            },
            None => Progress {
                queued,
                running: false,
                source: String::new(),
                finished_at: unix_now(),
                ..current
            },
        };
        save(&mut tx, &gone_on).await?;
        tx.commit().await?;
        Ok(true)
    }
}
