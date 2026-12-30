use std::collections::HashMap;

use sqlx::PgConnection;

use crate::files::kinds::{self, ReadingState, now_micros, person_of};
use crate::files::kinds_settle::settle;
use crate::files::kinds_walk::{Feed, Wanted, lock, walk};
use crate::files::{Drive, PluginEntry};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

const MAX_PAGE: u32 = 500;
const FRESH: &str = "0.0.0";
const FOLDERS_IN_A_CALL: usize = 400;
const BATCHES_IN_A_CALL: usize = 4;
const POSITION: &str = "SELECT epoch, counter, pruned FROM plugin_kind_grants
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3)";
const SINCE: &str = "SELECT node_id, is_shown, is_told, seq FROM plugin_kind_seen
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND seq > $4 AND NOT is_dir
    ORDER BY seq LIMIT $5";
const TOLD: &str = "UPDATE plugin_kind_seen SET is_told = true
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND node_id = ANY($4)";
const RETRACTED: &str = "UPDATE plugin_kind_seen SET is_shown = false
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND node_id = ANY($4)";
const PRUNE: &str = "WITH pruned AS (
        DELETE FROM plugin_kind_seen
        WHERE (tenant, plugin_id, person_id) = ($1, $2, $3)
            AND is_gone AND NOT is_shown AND NOT is_dirty AND seq <= $4
        RETURNING seq
    )
    UPDATE plugin_kind_grants k
    SET pruned = greatest(k.pruned, (SELECT max(seq) FROM pruned))
    WHERE (k.tenant, k.plugin_id, k.person_id) = ($1, $2, $3)";
const RELIST: &str = "UPDATE plugin_kind_seen SET etag = ''
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND is_dir";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangePage {
    pub changed: Vec<PluginEntry>,
    pub gone: Vec<i64>,
    pub cursor: String,
    pub more: bool,
    pub anew: bool,
}

#[derive(Clone, Copy)]
struct Position {
    epoch: i64,
    seq: i64,
    pruned: i64,
}

impl Position {
    fn written(self) -> String {
        format!("{}.{}.{}", self.epoch, self.seq, self.pruned)
    }

    fn read(cursor: &str) -> CapabilityResult<Self> {
        let parts: Vec<Option<i64>> = cursor.split('.').map(|part| part.parse().ok()).collect();
        match parts[..] {
            [Some(epoch), Some(seq), Some(pruned)] => Ok(Self { epoch, seq, pruned }),
            _ => Err(CapabilityError::Invalid("not a cursor of changes".into())),
        }
    }

    const fn holds(self, (epoch, counter, pruned): (i64, i64, i64)) -> bool {
        self.epoch == epoch && self.seq <= counter && (self.pruned == pruned || self.seq >= pruned)
    }
}

pub(super) async fn relist(c: &mut PgConnection, feed: Feed<'_>) -> CapabilityResult<()> {
    sqlx::query(RELIST)
        .bind(feed.tenant)
        .bind(feed.plugin)
        .bind(feed.person)
        .execute(c)
        .await?;
    Ok(())
}

async fn marked(
    c: &mut PgConnection,
    query: &'static str,
    feed: Feed<'_>,
    nodes: &[i64],
) -> CapabilityResult<()> {
    sqlx::query(query)
        .bind(feed.tenant)
        .bind(feed.plugin)
        .bind(feed.person)
        .bind(nodes)
        .execute(c)
        .await?;
    Ok(())
}

impl Drive {
    pub async fn changes(
        &self,
        by: &Invocation,
        person: Option<&str>,
        (cursor, limit): (Option<&str>, u32),
    ) -> CapabilityResult<ChangePage> {
        let person = person_of(by, person)?;
        let asked = cursor.map(Position::read).transpose()?;
        let limit = limit.clamp(1, MAX_PAGE) as usize;
        let feed = Feed {
            tenant: &by.tenant,
            plugin: &by.plugin,
            person,
        };
        let mut tx = self.access.db.begin().await?;
        let is_alone = lock(&mut tx, feed).await?;
        let reading = kinds::reading(&mut tx, (&by.tenant, &by.plugin), person).await?;
        if reading.state != ReadingState::Given {
            return Err(CapabilityError::Denied);
        }
        if !is_alone {
            return Ok(ChangePage {
                changed: Vec::new(),
                gone: Vec::new(),
                cursor: cursor.unwrap_or(FRESH).to_owned(),
                more: true,
                anew: false,
            });
        }
        let wanted = Wanted {
            kinds: reading.kinds,
            with_shared: reading.with_shared,
        };
        let is_walking = walk(&mut tx, feed, &wanted, FOLDERS_IN_A_CALL).await?;
        let step = (BATCHES_IN_A_CALL, now_micros());
        let is_settling = settle(&self.access, &mut tx, feed, step).await?;
        let found: (i64, i64, i64) = sqlx::query_as(POSITION)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .fetch_one(&mut *tx)
            .await?;
        let held = asked.filter(|position| position.holds(found));
        let since = held.unwrap_or(Position {
            epoch: found.0,
            seq: 0,
            pruned: found.2,
        });
        let mut page = self.page(&mut tx, feed, since, limit).await?;
        page.anew = held.is_none() && asked.is_some_and(|position| position.epoch != 0);
        page.more |= is_walking || is_settling;
        tx.commit().await?;
        Ok(page)
    }

    async fn page(
        &self,
        c: &mut PgConnection,
        feed: Feed<'_>,
        since: Position,
        limit: usize,
    ) -> CapabilityResult<ChangePage> {
        let mut rows: Vec<(i64, bool, bool, i64)> = sqlx::query_as(SINCE)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(since.seq)
            .bind(i64::try_from(limit + 1).unwrap_or(i64::MAX))
            .fetch_all(&mut *c)
            .await?;
        let is_long = rows.len() > limit;
        rows.truncate(limit);
        let shown: Vec<i64> = rows.iter().filter(|row| row.1).map(|row| row.0).collect();
        let holder = (feed.tenant, feed.plugin);
        let mut seen: HashMap<_, _> = self
            .access
            .access_by_kind_on(c, holder, feed.person, &shown)
            .await?;
        let mut page = ChangePage {
            changed: Vec::new(),
            gone: Vec::new(),
            cursor: String::new(),
            more: is_long,
            anew: false,
        };
        let (mut told, mut retracted) = (Vec::new(), Vec::new());
        let mut reached = since;
        for (node, is_shown, is_told, seq) in rows {
            reached.seq = seq;
            if let Some(access) = seen.remove(&node) {
                page.changed.push(PluginEntry::shown(&access.entry, false));
                told.push(node);
                continue;
            }
            if is_told {
                page.gone.push(node);
            }
            if is_shown {
                retracted.push(node);
            }
        }
        marked(c, TOLD, feed, &told).await?;
        marked(c, RETRACTED, feed, &retracted).await?;
        sqlx::query(PRUNE)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(since.seq)
            .execute(&mut *c)
            .await?;
        page.cursor = reached.written();
        Ok(page)
    }
}
