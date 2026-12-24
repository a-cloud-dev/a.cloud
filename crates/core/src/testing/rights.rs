use sqlx::PgExecutor;

use crate::Result;

pub async fn lagging_node<'e>(db: impl PgExecutor<'e>, node: &str) -> Result<()> {
    sqlx::query("INSERT INTO plugin_rights_nodes (node, revision) VALUES ($1, 0)")
        .bind(node)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn knows_node<'e>(db: impl PgExecutor<'e>, node: &str) -> Result<bool> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM plugin_rights_nodes WHERE node = $1)")
            .bind(node)
            .fetch_one(db)
            .await?,
    )
}

pub async fn cut_channel(db: impl PgExecutor<'_>, channel: &str) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FILTER (WHERE pg_terminate_backend(pid)) FROM pg_stat_activity
         WHERE datname = current_database() AND query ILIKE 'LISTEN%' || $1 || '%'",
    )
    .bind(channel)
    .fetch_one(db)
    .await?)
}
