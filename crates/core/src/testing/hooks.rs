use sqlx::PgPool;

use crate::Result;

pub async fn age_repeats(db: &PgPool, seconds: i64) -> Result<()> {
    sqlx::query("UPDATE plugin_webhook_repeats SET at = at - $1")
        .bind(seconds)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn queued_hooks(db: &PgPool, plugin: &str) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM plugin_work WHERE plugin_id = $1 AND kind = 'webhook'",
    )
    .bind(plugin)
    .fetch_one(db)
    .await?)
}

pub async fn hook_rows(db: &PgPool, plugin: &str) -> Result<Vec<(i64, String)>> {
    Ok(sqlx::query_as(
        "SELECT id, payload::text FROM plugin_work WHERE plugin_id = $1 AND kind = 'webhook'",
    )
    .bind(plugin)
    .fetch_all(db)
    .await?)
}
