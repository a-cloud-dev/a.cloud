use sqlx::PgExecutor;

use crate::Result;

pub async fn secret_rows<'e>(db: impl PgExecutor<'e>) -> Result<Vec<(String, String)>> {
    Ok(
        sqlx::query_as("SELECT sealed, host FROM plugin_secrets ORDER BY name")
            .fetch_all(db)
            .await?,
    )
}

pub async fn fill_secrets<'e>(
    db: impl PgExecutor<'e>,
    plugin: &str,
    (host, person): (&str, Option<i64>),
    count: i32,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugin_secrets (tenant, plugin_id, name, sealed, host, person_id, updated_at)
         SELECT 'main', $1, 'filled:' || coalesce($3::text, 'app') || ':' || n, '', $2, $3, 0
         FROM generate_series(1, $4) AS n",
    )
    .bind(plugin)
    .bind(host)
    .bind(person)
    .bind(count)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn give_secret<'e>(db: impl PgExecutor<'e>, name: &str, person: i64) -> Result<()> {
    sqlx::query("UPDATE plugin_secrets SET person_id = $2 WHERE name = $1")
        .bind(name)
        .bind(person)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn drop_secret<'e>(
    db: impl PgExecutor<'e>,
    (plugin, name): (&str, &str),
    by: Option<i64>,
) -> Result<()> {
    sqlx::query("SELECT plugin_drop_secret($1, 'main', $2, jsonb_build_object('by', $3::bigint))")
        .bind(plugin)
        .bind(name)
        .bind(by)
        .execute(db)
        .await?;
    Ok(())
}
