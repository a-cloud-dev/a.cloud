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

pub async fn copies_of<'e>(db: impl PgExecutor<'e>, id: &str, count: i32) -> Result<u64> {
    let made = sqlx::query(
        "INSERT INTO plugin_resources (tenant, plugin_id, kind, resource_id, owner_id, created_at)
         SELECT r.tenant, r.plugin_id, r.kind, r.resource_id || '-' || n, r.owner_id, r.created_at
         FROM plugin_resources r, generate_series(1, $2) n WHERE r.resource_id = $1",
    )
    .bind(id)
    .bind(count)
    .execute(db)
    .await?;
    Ok(made.rows_affected())
}

pub async fn add_network_zone<'e>(db: impl PgExecutor<'e>, id: &str) -> Result<()> {
    sqlx::query("INSERT INTO network_zones (id, label, rank, created_at) VALUES ($1, $1, 7, 0)")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn add_exposure_policy(c: &mut PgConnection, plugin: &str, zone: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO exposure_policies (target_kind, target_id, min_zone_id)
         VALUES ('plugin', $1, $2)",
    )
    .bind(plugin)
    .bind(zone)
    .execute(c)
    .await?;
    Ok(())
}

pub async fn lock_thing(c: &mut PgConnection, id: &str) -> Result<()> {
    sqlx::query("SELECT 1 FROM plugin_resources WHERE resource_id = $1 FOR UPDATE")
        .bind(id)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn waiting_for_a_lock<'e>(db: impl PgExecutor<'e>) -> Result<i64> {
    let count = sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity
         WHERE datname = current_database() AND wait_event_type = 'Lock'",
    )
    .fetch_one(db)
    .await?;
    Ok(count)
}

pub async fn is_met(c: &mut PgConnection, person: i64) -> Result<bool> {
    let met =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM plugin_people WHERE person_id = $1)")
            .bind(person)
            .fetch_one(c)
            .await?;
    Ok(met)
}
