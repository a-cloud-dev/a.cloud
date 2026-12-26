use sqlx::{PgPool, Postgres, Transaction};

use crate::Result;

pub async fn hold_audit(db: &PgPool) -> Result<Transaction<'static, Postgres>> {
    let mut held = db.begin().await?;
    sqlx::query("LOCK TABLE audit_events IN EXCLUSIVE MODE")
        .execute(&mut *held)
        .await?;
    Ok(held)
}

pub async fn hold_server(
    db: &PgPool,
    plugin: &str,
    host: &str,
) -> Result<Transaction<'static, Postgres>> {
    let mut held = db.begin().await?;
    sqlx::query("SELECT 1 FROM plugin_servers WHERE plugin_id = $1 AND host = $2 FOR UPDATE")
        .bind(plugin)
        .bind(host)
        .execute(&mut *held)
        .await?;
    Ok(held)
}

pub async fn drop_server(
    held: &mut Transaction<'static, Postgres>,
    plugin: &str,
    host: &str,
) -> Result<()> {
    sqlx::query("DELETE FROM plugin_servers WHERE plugin_id = $1 AND host = $2")
        .bind(plugin)
        .bind(host)
        .execute(&mut **held)
        .await?;
    Ok(())
}

pub async fn audit_details(db: &PgPool, action: &str) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar("SELECT details::text FROM audit_events WHERE action = $1 ORDER BY id")
            .bind(action)
            .fetch_all(db)
            .await?,
    )
}

pub async fn hold_servers(db: &PgPool) -> Result<Transaction<'static, Postgres>> {
    let mut held = db.begin().await?;
    sqlx::query("LOCK TABLE plugin_rights_nodes IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *held)
        .await?;
    Ok(held)
}

pub async fn hold_forgotten(db: &PgPool, person: i64) -> Result<Transaction<'static, Postgres>> {
    let mut held = db.begin().await?;
    sqlx::query("UPDATE users SET remember_token = NULL WHERE id = $1")
        .bind(person)
        .execute(&mut *held)
        .await?;
    Ok(held)
}

pub async fn end_sign_ins(mut held: Transaction<'static, Postgres>, person: i64) -> Result<()> {
    sqlx::query("DELETE FROM login_sessions WHERE user_id = $1")
        .bind(person)
        .execute(&mut *held)
        .await?;
    held.commit().await?;
    Ok(())
}

pub async fn hold_written(db: &PgPool, plugin: &str) -> Result<Transaction<'static, Postgres>> {
    let mut held = db.begin().await?;
    sqlx::query(
        "INSERT INTO plugin_secrets (tenant, plugin_id, name, sealed, host, updated_at)
         VALUES ('main', $1, 'held', '', '', 0)",
    )
    .bind(plugin)
    .execute(&mut *held)
    .await?;
    Ok(held)
}
