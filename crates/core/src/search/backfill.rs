use serde::{Deserialize, Serialize};

use super::Search;
use crate::Result;
use crate::secret::unix_now;

pub const BATCH: i64 = 1000;
pub const MAX_PENDING: i64 = 5000;

struct Source {
    kind: &'static str,
    select: &'static str,
}

const SOURCES: [Source; 4] = [
    Source {
        kind: "files",
        select: "SELECT 1::smallint, id FROM nodes WHERE id > $1 AND parent_id IS NOT NULL ORDER BY id LIMIT $2",
    },
    Source {
        kind: "calendar and contacts",
        select: "SELECT (CASE component WHEN 'VEVENT' THEN 6 ELSE 7 END)::smallint, id FROM dav_objects
                 WHERE id > $1 AND component IN ('VEVENT', 'VCARD') ORDER BY id LIMIT $2",
    },
    Source {
        kind: "mail",
        select: "SELECT 4::smallint, id FROM mail_messages WHERE id > $1 ORDER BY id LIMIT $2",
    },
    Source {
        kind: "chat",
        select: "SELECT 5::smallint, stream_pos FROM chat_events
                 WHERE stream_pos > $1 AND event_type = 'm.room.message' ORDER BY stream_pos LIMIT $2",
    },
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    source: usize,
    last: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub queued: i64,
    pub next: Option<Cursor>,
}

impl Cursor {
    pub fn label(self) -> &'static str {
        SOURCES
            .get(self.source)
            .map_or("done", |source| source.kind)
    }
}

impl Search {
    pub async fn backfill_step(&self, at: Cursor, batch: i64) -> Result<Step> {
        let Some(source) = SOURCES.get(at.source) else {
            return Ok(Step {
                queued: 0,
                next: None,
            });
        };
        let queued: Vec<(i64,)> = sqlx::query_as(&format!(
            "WITH picked(kind, id) AS ({}) SELECT picked.id FROM picked,
             LATERAL search_touch(picked.kind, picked.id, 1::smallint, 0::smallint, 0) ORDER BY picked.id",
            source.select
        ))
        .bind(at.last)
        .bind(batch)
        .fetch_all(&self.db)
        .await?;
        let next = match queued.last() {
            Some((last,)) if i64::try_from(queued.len()).unwrap_or(0) >= batch => Cursor {
                source: at.source,
                last: *last,
            },
            _ => Cursor {
                source: at.source + 1,
                last: 0,
            },
        };
        Ok(Step {
            queued: i64::try_from(queued.len()).unwrap_or(0),
            next: (next.source < SOURCES.len()).then_some(next),
        })
    }

    pub async fn backfill_pending(&self) -> Result<i64> {
        Ok(self.backlog().await?.pending)
    }

    pub async fn backfill_all(&self) -> Result<i64> {
        let (mut cursor, mut total) = (Some(Cursor::default()), 0);
        while let Some(at) = cursor {
            let step = self.backfill_step(at, BATCH).await?;
            total += step.queued;
            cursor = step.next;
        }
        Ok(total)
    }
}

const KEY: &str = "search.backfill";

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

impl Search {
    pub async fn backfill_progress(&self) -> Result<Progress> {
        let stored = self.settings.get(KEY).await?;
        Ok(stored
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    async fn save_backfill(&self, progress: &Progress) -> Result<()> {
        let text = serde_json::to_string(progress).unwrap_or_default();
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES ($1, $2)
             ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(KEY)
        .bind(text)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn backfill_start(&self) -> Result<Progress> {
        let current = self.backfill_progress().await?;
        if current.running {
            return Ok(current);
        }
        let total: i64 = sqlx::query_scalar(
            "SELECT (SELECT count(*) FROM nodes WHERE parent_id IS NOT NULL)
                  + (SELECT count(*) FROM dav_objects WHERE component IN ('VEVENT', 'VCARD'))
                  + (SELECT count(*) FROM mail_messages)
                  + (SELECT count(*) FROM chat_events WHERE event_type = 'm.room.message')",
        )
        .fetch_one(&self.db)
        .await?;
        let progress = Progress {
            running: true,
            total,
            source: Cursor::default().label().to_owned(),
            started_at: unix_now(),
            ..Progress::default()
        };
        self.save_backfill(&progress).await?;
        Ok(progress)
    }

    pub async fn backfill_tick(&self) -> Result<bool> {
        let mut progress = self.backfill_progress().await?;
        if !progress.running || self.backfill_pending().await? > MAX_PENDING {
            return Ok(false);
        }
        let step = self.backfill_step(progress.cursor, BATCH).await?;
        progress.queued += step.queued;
        match step.next {
            Some(next) => {
                progress.cursor = next;
                progress.source = next.label().to_owned();
            }
            None => {
                progress.running = false;
                progress.finished_at = unix_now();
                progress.source = String::new();
            }
        }
        self.save_backfill(&progress).await?;
        Ok(true)
    }
}
