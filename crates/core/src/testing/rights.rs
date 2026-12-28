use std::time::Duration;

use acloud_rights::is_known_capability;
use sqlx::{Connection, PgConnection, PgExecutor, PgPool};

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

pub async fn listening_connections<'e>(db: impl PgExecutor<'e>) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity
         WHERE datname = current_database() AND query ILIKE 'LISTEN%'",
    )
    .fetch_one(db)
    .await?)
}

pub async fn open_connections(url: &str) -> Result<i64> {
    let mut asking = PgConnection::connect(url).await?;
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity
         WHERE datname = current_database() AND pid <> pg_backend_pid()
           AND backend_type = 'client backend'",
    )
    .fetch_one(&mut asking)
    .await?)
}

pub async fn nodes_waited_for(url: &str) -> Result<i64> {
    let mut asking = PgConnection::connect(url).await?;
    Ok(
        sqlx::query_scalar("SELECT count(*) FROM plugin_rights_nodes")
            .fetch_one(&mut asking)
            .await?,
    )
}

pub async fn mute_notifications(db: impl PgExecutor<'_>) -> Result<()> {
    sqlx::query(
        r"DO $mute$
        DECLARE found oid;
        BEGIN
            FOR found IN SELECT oid FROM pg_proc
                WHERE pronamespace = 'public'::regnamespace AND prosrc LIKE '%pg_notify%'
            LOOP
                EXECUTE regexp_replace(
                    pg_get_functiondef(found), 'PERFORM pg_notify\([^;]*;', 'PERFORM 1;', 'g');
            END LOOP;
        END $mute$",
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn rewrite_stored_port(db: &PgPool, plugin: &str, port: i32) -> Result<()> {
    sqlx::query(
        "UPDATE plugin_component_artifacts
         SET manifest_json = jsonb_set(manifest_json, '{ports,0,port}', to_jsonb($2::integer))
         WHERE plugin_id = $1",
    )
    .bind(plugin)
    .bind(port)
    .execute(db)
    .await?;
    sqlx::query(
        "UPDATE plugin_component_grants SET resource = $2::integer::text
         WHERE plugin_id = $1 AND capability LIKE 'inbound%'",
    )
    .bind(plugin)
    .bind(port)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn stall_rights(db: PgPool, lasting: Duration) -> Result<()> {
    let mut stalled = db.begin().await?;
    sqlx::query("LOCK TABLE plugin_rights_revision, plugins IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *stalled)
        .await?;
    tokio::spawn(async move {
        tokio::time::sleep(lasting).await;
        let _ = stalled.rollback().await;
    });
    Ok(())
}

pub async fn raising_tables<'e>(db: impl PgExecutor<'e>) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT c.relname::text FROM pg_trigger t
         JOIN pg_class c ON c.oid = t.tgrelid
         JOIN pg_proc p ON p.oid = t.tgfoid
         WHERE p.proname = 'raise_plugin_rights_revision' ORDER BY 1",
    )
    .fetch_all(db)
    .await?)
}

const HOLDS: &str = include_str!("holds_capability.sql");

pub async fn holds(
    c: &mut PgConnection,
    scope: &str,
    generation: i64,
    plugin: &str,
    capability: &str,
    resource: Option<&str>,
) -> Result<bool> {
    if !is_known_capability(capability) {
        return Ok(false);
    }
    Ok(sqlx::query_scalar(HOLDS)
        .bind(scope)
        .bind(generation)
        .bind(plugin)
        .bind(capability)
        .bind(resource.unwrap_or_default())
        .fetch_one(c)
        .await?)
}
