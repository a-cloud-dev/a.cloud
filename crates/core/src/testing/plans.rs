use std::collections::BTreeMap;
use std::time::Duration;

use sqlx::{Connection, PgConnection, PgPool};

const LOOK_AGAIN: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, Debug)]
pub enum Plans {
    Custom,
    Generic,
}

impl Plans {
    pub const BOTH: [Self; 2] = [Self::Custom, Self::Generic];

    const fn mode(self) -> &'static str {
        match self {
            Self::Custom => "force_custom_plan",
            Self::Generic => "force_generic_plan",
        }
    }
}

pub async fn plan_here(c: &mut PgConnection, plans: Plans) -> sqlx::Result<()> {
    let set = format!("SET LOCAL plan_cache_mode = {}", plans.mode());
    sqlx::query(&set).execute(c).await?;
    Ok(())
}

pub async fn plan_everywhere(url: &str, plans: Plans) -> sqlx::Result<()> {
    let mut c = PgConnection::connect(url).await?;
    let name: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&mut c)
        .await?;
    for set in [
        format!("plan_cache_mode = {}", plans.mode()),
        "track_functions = 'all'".to_owned(),
    ] {
        let set = format!("ALTER DATABASE \"{name}\" SET {set}");
        sqlx::query(&set).execute(&mut c).await?;
    }
    end_connections(&mut c).await
}

#[derive(Clone, Debug, Default)]
pub struct Work {
    pub blocks: BTreeMap<String, i64>,
    pub calls: BTreeMap<String, i64>,
}

pub async fn work_so_far(url: &str) -> sqlx::Result<Work> {
    let mut c = PgConnection::connect(url).await?;
    end_connections(&mut c).await?;
    let blocks: Vec<(String, i64)> = sqlx::query_as(
        "SELECT schemaname || '.' || relname,
             (COALESCE(heap_blks_read, 0) + COALESCE(heap_blks_hit, 0)
              + COALESCE(idx_blks_read, 0) + COALESCE(idx_blks_hit, 0))::bigint
         FROM pg_statio_user_tables",
    )
    .fetch_all(&mut c)
    .await?;
    let calls: Vec<(String, i64)> = sqlx::query_as(
        "SELECT schemaname || '.' || funcname, sum(calls)::bigint
         FROM pg_stat_user_functions GROUP BY 1",
    )
    .fetch_all(&mut c)
    .await?;
    Ok(Work {
        blocks: blocks.into_iter().collect(),
        calls: calls.into_iter().collect(),
    })
}

async fn end_connections(c: &mut PgConnection) -> sqlx::Result<()> {
    let ended: Vec<i32> = sqlx::query_scalar(
        "SELECT pid FROM pg_stat_activity
         WHERE datname = current_database() AND pid <> pg_backend_pid()
             AND backend_type = 'client backend' AND query NOT LIKE 'LISTEN%'",
    )
    .fetch_all(&mut *c)
    .await?;
    sqlx::query("SELECT pg_terminate_backend(pid) FROM unnest($1::int[]) AS pid")
        .bind(&ended)
        .execute(&mut *c)
        .await?;
    while sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE pid = ANY($1))")
        .bind(&ended)
        .fetch_one(&mut *c)
        .await?
    {
        tokio::time::sleep(LOOK_AGAIN).await;
    }
    Ok(())
}

pub async fn looks_into(c: &mut PgConnection, table: &str) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT (COALESCE(seq_scan, 0) + COALESCE(idx_scan, 0))::bigint
         FROM pg_stat_xact_user_tables WHERE relname = $1",
    )
    .bind(table)
    .fetch_one(c)
    .await
}

pub async fn rows_read(c: &mut PgConnection, table: &str) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT (COALESCE(seq_tup_read, 0) + COALESCE(idx_tup_fetch, 0))::bigint
         FROM pg_stat_xact_user_tables WHERE relname = $1",
    )
    .bind(table)
    .fetch_one(c)
    .await
}

pub async fn share_everything_below(db: &PgPool, folder: i64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO shares (node_id, sharer_id, token, permissions, created_at)
         SELECT id, owner_id, 'tok' || id, 1, 0 FROM nodes WHERE parent_id = $1",
    )
    .bind(folder)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn fill_folder(db: &PgPool, folder: i64, count: i32) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, mime, etag, mtime, created_at)
         SELECT owner_id, id, 'needle ' || lpad(n::text, 5, '0'), TRUE,
             'httpd/unix-directory', fresh_etag(), 0, 0
         FROM nodes, generate_series(1, $2) AS n WHERE id = $1",
    )
    .bind(folder)
    .bind(count)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn trash_all_below(db: &PgPool, folder: i64) -> sqlx::Result<()> {
    sqlx::query("UPDATE nodes SET trashed_at = 1 WHERE parent_id = $1")
        .bind(folder)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn left_to_index(db: &PgPool) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM search_outbox")
        .fetch_one(db)
        .await
}
