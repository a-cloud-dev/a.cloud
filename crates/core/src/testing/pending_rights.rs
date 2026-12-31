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
