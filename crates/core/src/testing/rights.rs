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
