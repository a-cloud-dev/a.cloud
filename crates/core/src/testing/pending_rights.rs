use sqlx::{PgConnection, PgExecutor};

use crate::Result;

pub async fn apply_rights(c: &mut PgConnection, token: &str) -> Option<String> {
    let applied = sqlx::query("SELECT acloud_plugin_host.apply($1)")
        .bind(token)
        .execute(c)
        .await;
    let error = applied.err()?;
    let code = error.as_database_error().and_then(|known| known.code());
    Some(code.map_or_else(|| error.to_string(), |code| code.into_owned()))
}

pub async fn statement(c: &mut PgConnection, text: &'static str) -> Result<()> {
    sqlx::query(text).execute(c).await?;
    Ok(())
}

pub async fn waiting_rights<'e>(db: impl PgExecutor<'e>) -> Result<i64> {
    let count = sqlx::query_scalar("SELECT count(*) FROM plugin_rights_pending")
        .fetch_one(db)
        .await?;
    Ok(count)
}

pub async fn expire_rights<'e>(db: impl PgExecutor<'e>) -> Result<()> {
    sqlx::query("UPDATE plugin_rights_pending SET expires_at = clock_timestamp()")
        .execute(db)
        .await?;
    Ok(())
}

pub async fn guarded_rooms<'e>(db: impl PgExecutor<'e>) -> Result<i64> {
    let count = sqlx::query_scalar("SELECT count(*) FROM plugin_live_guards")
        .fetch_one(db)
        .await?;
    Ok(count)
}

pub async fn withdraw_grant<'e>(
    db: impl PgExecutor<'e>,
    plugin: &str,
    capability: &str,
) -> Result<u64> {
    let gone =
        sqlx::query("DELETE FROM plugin_component_grants WHERE plugin_id = $1 AND capability = $2")
            .bind(plugin)
            .bind(capability)
            .execute(db)
            .await?;
    Ok(gone.rows_affected())
}

pub async fn process_of(c: &mut PgConnection) -> Result<i32> {
    let id = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(c)
        .await?;
    Ok(id)
}

pub async fn end_process(c: &mut PgConnection, id: i32) -> Result<()> {
    sqlx::query("SELECT pg_terminate_backend($1, 5000)")
        .bind(id)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn search_entries_about<'e>(db: impl PgExecutor<'e>, id: &str) -> Result<i64> {
    let count = sqlx::query_scalar(
        "SELECT count(*) FROM plugin_search_entries e, jsonb_array_elements(e.about) a
         WHERE a ->> 'id' = $1",
    )
    .bind(id)
    .fetch_one(db)
    .await?;
    Ok(count)
}

pub async fn crowd<'e>(db: impl PgExecutor<'e>, like: i64, count: i32) -> Result<Vec<i64>> {
    let people = sqlx::query_scalar(
        "INSERT INTO users (username, display_name, password, created_at)
         SELECT 'crowd' || n, 'crowd' || n, u.password, u.created_at
         FROM users u, generate_series(1, $2) n WHERE u.id = $1
         RETURNING id",
    )
    .bind(like)
    .bind(count)
    .fetch_all(db)
    .await?;
    Ok(people)
}
