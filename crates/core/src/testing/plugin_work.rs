use sqlx::PgExecutor;

use crate::Result;

pub async fn waiting_work<'e>(db: impl PgExecutor<'e>, plugin: &str) -> Result<i64> {
    Ok(
        sqlx::query_scalar("SELECT count(*) FROM plugin_work WHERE plugin_id = $1")
            .bind(plugin)
            .fetch_one(db)
            .await?,
    )
}

pub async fn work_errors<'e>(db: impl PgExecutor<'e>, plugin: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT error FROM plugin_work WHERE plugin_id = $1 AND error IS NOT NULL ORDER BY id",
    )
    .bind(plugin)
    .fetch_all(db)
    .await?)
}

pub async fn fill_work(db: &sqlx::PgPool, plugin: &str, count: i32) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugin_work (scope, tenant, plugin_id, kind, name, payload, run_at, created_at)
         SELECT 'instance', 'main', $1, 'job', 'digest', 'null', 0, 0
         FROM generate_series(1, $2)",
    )
    .bind(plugin)
    .bind(count)
    .execute(db)
    .await?;
    Ok(())
}
