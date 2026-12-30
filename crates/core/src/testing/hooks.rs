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

pub async fn add_old_repeats(db: &PgPool, many: i32) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugin_webhook_repeats (key_hash, body_hash, at)
         SELECT key_hash, 'old-' || number, 0
         FROM (SELECT key_hash FROM plugin_webhooks LIMIT 1) AS hook,
              generate_series(1, $1) AS number",
    )
    .bind(many)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn old_repeats(db: &PgPool) -> Result<i64> {
    Ok(
        sqlx::query_scalar("SELECT count(*) FROM plugin_webhook_repeats WHERE at = 0")
            .fetch_one(db)
            .await?,
    )
}
