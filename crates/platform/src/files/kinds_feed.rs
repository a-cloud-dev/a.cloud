use sqlx::PgConnection;

use crate::files::kinds::{self, ReadingState};
use crate::files::kinds_walk::{Feed, Wanted, lock, walk};
use crate::files::{Drive, FileAccess, PluginEntry, node_of};
use acloud_base::secret::unix_now;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

const MAX_PAGE: u32 = 500;
const FOLDERS_IN_A_CALL: usize = 400;
const PAGES_IN_A_STEP: usize = 4;
const SINCE: &str = "SELECT node_id, is_gone, seq FROM plugin_kind_seen
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND seq > $4 AND NOT is_dir
    ORDER BY seq LIMIT $5";
const HELD: &str = "SELECT node_id FROM plugin_kind_seen
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND node_id > $4
        AND NOT is_dir AND NOT is_gone
    ORDER BY node_id LIMIT $5";
const HIDE: &str = "UPDATE plugin_kind_seen SET is_gone = true, seq = nextval('plugin_kind_seq')
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND node_id = ANY($4)";
const DUE_AGAIN: &str = "SELECT look_again OR compared_at BETWEEN 1 AND $4 AS relist,
        compared_at = 0 OR compared_at <= $4 AS is_compared, hide_after
    FROM plugin_kind_grants WHERE (tenant, plugin_id, person_id) = ($1, $2, $3)";
const COMPARING: &str = "UPDATE plugin_kind_grants
    SET look_again = false, hide_after = $4,
        compared_at = CASE WHEN $5 THEN $6 ELSE compared_at END
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3)";
const COMPARE_AFTER: i64 = 24 * 3600;
const RELIST: &str = "UPDATE plugin_kind_seen SET etag = ''
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND is_dir";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangePage {
    pub changed: Vec<PluginEntry>,
    pub gone: Vec<i64>,
    pub cursor: String,
    pub more: bool,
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

async fn hide_unreadable(
    access: &FileAccess,
    c: &mut PgConnection,
    feed: Feed<'_>,
    mut after: i64,
) -> CapabilityResult<Option<i64>> {
    for _ in 0..PAGES_IN_A_STEP {
        let nodes: Vec<i64> = sqlx::query_scalar(HELD)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(after)
            .bind(i64::from(MAX_PAGE))
            .fetch_all(&mut *c)
            .await?;
        let Some(&last) = nodes.last() else {
            return Ok(None);
        };
        let holder = (feed.tenant, feed.plugin);
        let seen = access.access_by_kind(holder, feed.person, &nodes).await?;
        let hidden: Vec<i64> = nodes
            .into_iter()
            .filter(|node| !seen.contains_key(node))
            .collect();
        sqlx::query(HIDE)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(hidden)
            .execute(&mut *c)
            .await?;
        after = last;
    }
    Ok(Some(after))
}

pub(super) async fn refresh(
    access: &FileAccess,
    c: &mut PgConnection,
    feed: Feed<'_>,
    wanted: &Wanted,
    folders: usize,
) -> CapabilityResult<bool> {
    let now = unix_now();
    let (is_relisting, is_compared, mut hide_after): (bool, bool, Option<i64>) =
        sqlx::query_as(DUE_AGAIN)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(now - COMPARE_AFTER)
            .fetch_one(&mut *c)
            .await?;
    if is_relisting {
        relist(c, feed).await?;
        hide_after = Some(0);
    }
    let is_walking = walk(c, feed, wanted, folders).await?;
    if let (Some(after), false) = (hide_after, is_walking) {
        hide_after = hide_unreadable(access, c, feed, after).await?;
    }
    sqlx::query(COMPARING)
        .bind(feed.tenant)
        .bind(feed.plugin)
        .bind(feed.person)
        .bind(hide_after)
        .bind(is_compared)
        .bind(now)
        .execute(c)
        .await?;
    Ok(is_walking || hide_after.is_some())
}

impl Drive {
    pub async fn changes(
        &self,
        by: &Invocation,
        person: Option<&str>,
        (cursor, limit): (Option<&str>, u32),
    ) -> CapabilityResult<ChangePage> {
        let person = kinds::person_of(by, person)?;
        let since = cursor.map(node_of).transpose()?.unwrap_or_default();
        let limit = limit.clamp(1, MAX_PAGE) as usize;
        let feed = Feed {
            tenant: &by.tenant,
            plugin: &by.plugin,
            person,
        };
        let mut tx = self.access.db.begin().await?;
        lock(&mut tx, feed).await?;
        let reading = kinds::reading(&mut tx, (&by.tenant, &by.plugin), person).await?;
        if reading.state != ReadingState::Given {
            return Err(CapabilityError::Denied);
        }
        let wanted = Wanted {
            kinds: reading.kinds,
            with_shared: reading.with_shared,
        };
        let is_walking = refresh(&self.access, &mut tx, feed, &wanted, FOLDERS_IN_A_CALL).await?;
        let mut rows: Vec<(i64, bool, i64)> = sqlx::query_as(SINCE)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(since)
            .bind(i64::try_from(limit + 1).unwrap_or(i64::MAX))
            .fetch_all(&mut *tx)
            .await?;
        tx.commit().await?;
        let is_long = rows.len() > limit;
        rows.truncate(limit);
        let listed: Vec<i64> = rows.iter().filter(|row| !row.1).map(|row| row.0).collect();
        let holder = (feed.tenant, feed.plugin);
        let mut seen = self.access.access_by_kind(holder, person, &listed).await?;
        let mut page = ChangePage {
            changed: Vec::new(),
            gone: Vec::new(),
            cursor: rows.last().map_or(since, |row| row.2).to_string(),
            more: is_long || is_walking,
        };
        for (node, _, _) in rows {
            match seen.remove(&node) {
                Some(access) => page.changed.push(PluginEntry::shown(&access.entry, false)),
                None => page.gone.push(node),
            }
        }
        Ok(page)
    }
}
