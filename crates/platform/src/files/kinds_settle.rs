use std::collections::HashMap;

use sqlx::PgConnection;

use crate::files::FileAccess;
use crate::files::kinds_walk::Feed;
use acloud_rights::Result as CapabilityResult;

const DIRTY: &str = "SELECT node_id, is_gone, is_shown, is_told FROM plugin_kind_seen
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND is_dirty AND NOT is_dir
    ORDER BY node_id LIMIT $4";
const HELD: &str = "SELECT node_id, is_gone, is_shown, is_told FROM plugin_kind_seen
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND node_id > $4
        AND NOT is_dir AND NOT is_gone
    ORDER BY node_id LIMIT $5";
const NUMBERS: &str = "UPDATE plugin_kind_grants SET counter = counter + $4
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) RETURNING counter - $4";
const SAY: &str = "UPDATE plugin_kind_seen s
    SET seq = $4 + said.number, is_shown = said.is_shown, is_dirty = false,
        gone_at = CASE WHEN said.is_shown THEN NULL ELSE $7 END
    FROM unnest($5::bigint[], $6::boolean[])
        WITH ORDINALITY AS said (node_id, is_shown, number)
    WHERE (s.tenant, s.plugin_id, s.person_id, s.node_id) = ($1, $2, $3, said.node_id)";
const FORGET: &str = "DELETE FROM plugin_kind_seen
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND node_id = ANY($4)
        AND is_gone AND NOT is_told";
const HUSH: &str = "UPDATE plugin_kind_seen SET is_dirty = false, is_shown = false,
        seq = CASE WHEN is_told THEN seq END
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND node_id = ANY($4)";
const SAME: &str = "UPDATE plugin_kind_seen SET is_dirty = false
    WHERE (tenant, plugin_id, person_id) = ($1, $2, $3) AND node_id = ANY($4)";

pub(super) const BATCH: i64 = 500;

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
struct Row {
    node_id: i64,
    is_gone: bool,
    is_shown: bool,
    is_told: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Why {
    Changed,
    Compared,
}

#[derive(Default)]
struct Verdict {
    said: Vec<i64>,
    is_shown: Vec<bool>,
    hushed: Vec<i64>,
    same: Vec<i64>,
}

impl Verdict {
    fn of(rows: &[Row], readable: &HashMap<i64, ()>, why: Why) -> Self {
        let mut verdict = Self::default();
        for row in rows {
            let is_readable = !row.is_gone && readable.contains_key(&row.node_id);
            if is_readable && (why == Why::Changed || !row.is_shown) {
                verdict.say(row.node_id, true);
            } else if is_readable {
                verdict.same.push(row.node_id);
            } else if row.is_shown && row.is_told {
                verdict.say(row.node_id, false);
            } else if row.is_told {
                verdict.same.push(row.node_id);
            } else {
                verdict.hushed.push(row.node_id);
            }
        }
        verdict
    }

    fn say(&mut self, node: i64, is_shown: bool) {
        self.said.push(node);
        self.is_shown.push(is_shown);
    }
}

async fn judge(
    access: &FileAccess,
    c: &mut PgConnection,
    feed: Feed<'_>,
    (rows, why, now): (&[Row], Why, i64),
) -> CapabilityResult<()> {
    let present: Vec<i64> = rows
        .iter()
        .filter(|row| !row.is_gone)
        .map(|row| row.node_id)
        .collect();
    let holder = (feed.tenant, feed.plugin);
    let found = access
        .access_by_kind_on(c, holder, feed.person, &present)
        .await?;
    let readable = found.into_keys().map(|node| (node, ())).collect();
    let verdict = Verdict::of(rows, &readable, why);
    if !verdict.said.is_empty() {
        let before: i64 = sqlx::query_scalar(NUMBERS)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(i64::try_from(verdict.said.len()).unwrap_or(i64::MAX))
            .fetch_one(&mut *c)
            .await?;
        sqlx::query(SAY)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(before)
            .bind(&verdict.said)
            .bind(&verdict.is_shown)
            .bind(now)
            .execute(&mut *c)
            .await?;
    }
    for (query, nodes) in [
        (FORGET, &verdict.hushed),
        (HUSH, &verdict.hushed),
        (SAME, &verdict.same),
    ] {
        sqlx::query(query)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(nodes)
            .execute(&mut *c)
            .await?;
    }
    Ok(())
}

pub(super) async fn settle(
    access: &FileAccess,
    c: &mut PgConnection,
    feed: Feed<'_>,
    (batches, now): (usize, i64),
) -> CapabilityResult<bool> {
    for _ in 0..batches {
        let rows: Vec<Row> = sqlx::query_as(DIRTY)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(BATCH)
            .fetch_all(&mut *c)
            .await?;
        if rows.is_empty() {
            return Ok(false);
        }
        judge(access, c, feed, (&rows, Why::Changed, now)).await?;
    }
    Ok(true)
}

pub(super) async fn sweep(
    access: &FileAccess,
    c: &mut PgConnection,
    feed: Feed<'_>,
    (mut after, batches, now): (i64, usize, i64),
) -> CapabilityResult<Option<i64>> {
    for _ in 0..batches {
        let rows: Vec<Row> = sqlx::query_as(HELD)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(after)
            .bind(BATCH)
            .fetch_all(&mut *c)
            .await?;
        let Some(last) = rows.last() else {
            return Ok(None);
        };
        after = last.node_id;
        judge(access, c, feed, (&rows, Why::Compared, now)).await?;
    }
    Ok(Some(after))
}
