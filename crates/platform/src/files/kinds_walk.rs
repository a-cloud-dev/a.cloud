use sqlx::PgConnection;

use acloud_base::secret::unix_now;
use acloud_rights::Result as CapabilityResult;

const ROOTS: &str = include_str!("../../sql/kind_roots.sql");
const DROP_TOPS: &str = include_str!("../../sql/kind_drop_tops.sql");
const ADD_TOPS: &str = include_str!("../../sql/kind_add_tops.sql");
const RENEW_TOPS: &str = include_str!("../../sql/kind_renew_tops.sql");
const PENDING: &str = include_str!("../../sql/kind_pending.sql");
const WALK: &str = include_str!("../../sql/kind_walk.sql");
const WALKED: &str = "UPDATE plugin_kind_seen s SET etag = w.etag
    FROM unnest($4::bigint[], $5::text[]) AS w (id, etag)
    WHERE (s.tenant, s.plugin_id, s.person_id, s.node_id) = ($1, $2, $3, w.id)";
const LOCK: &str = "SELECT pg_try_advisory_xact_lock(hashtextextended($1, 0))";

const FOLDERS_AT_ONCE: usize = 200;

#[derive(Clone, Copy)]
pub(super) struct Feed<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub person: i64,
}

pub(super) struct Wanted {
    pub kinds: Vec<String>,
    pub with_shared: bool,
}

pub(super) async fn lock(c: &mut PgConnection, feed: Feed<'_>) -> CapabilityResult<bool> {
    let name = format!("kind-feed:{}:{}:{}", feed.tenant, feed.plugin, feed.person);
    Ok(sqlx::query_scalar(LOCK).bind(name).fetch_one(c).await?)
}

async fn tops(c: &mut PgConnection, feed: Feed<'_>, wanted: &Wanted) -> CapabilityResult<()> {
    let roots: Vec<(i64, bool, String)> = sqlx::query_as(ROOTS)
        .bind(feed.person)
        .bind(wanted.with_shared)
        .bind(unix_now())
        .bind(&wanted.kinds)
        .fetch_all(&mut *c)
        .await?;
    let ids: Vec<i64> = roots.iter().map(|root| root.0).collect();
    sqlx::query(DROP_TOPS)
        .bind(feed.tenant)
        .bind(feed.plugin)
        .bind(feed.person)
        .bind(&ids)
        .execute(&mut *c)
        .await?;
    let folders: Vec<bool> = roots.iter().map(|root| root.1).collect();
    let etags: Vec<String> = roots.into_iter().map(|root| root.2).collect();
    for query in [RENEW_TOPS, ADD_TOPS] {
        sqlx::query(query)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(&ids)
            .bind(&folders)
            .bind(&etags)
            .execute(&mut *c)
            .await?;
    }
    Ok(())
}

async fn pending(
    c: &mut PgConnection,
    feed: Feed<'_>,
    limit: usize,
) -> CapabilityResult<Vec<(i64, String)>> {
    Ok(sqlx::query_as(PENDING)
        .bind(feed.tenant)
        .bind(feed.plugin)
        .bind(feed.person)
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .fetch_all(c)
        .await?)
}

pub(super) async fn walk(
    c: &mut PgConnection,
    feed: Feed<'_>,
    wanted: &Wanted,
    mut budget: usize,
) -> CapabilityResult<bool> {
    tops(c, feed, wanted).await?;
    while budget > 0 {
        let batch = pending(c, feed, budget.min(FOLDERS_AT_ONCE)).await?;
        if batch.is_empty() {
            return Ok(false);
        }
        budget = budget.saturating_sub(batch.len());
        let (folders, etags): (Vec<i64>, Vec<String>) = batch.into_iter().unzip();
        sqlx::query(WALK)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(&folders)
            .bind(&wanted.kinds)
            .execute(&mut *c)
            .await?;
        sqlx::query(WALKED)
            .bind(feed.tenant)
            .bind(feed.plugin)
            .bind(feed.person)
            .bind(&folders)
            .bind(&etags)
            .execute(&mut *c)
            .await?;
    }
    Ok(!pending(c, feed, 1).await?.is_empty())
}
