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

pub async fn refuse_audit_rows(db: &sqlx::PgPool) -> Result<()> {
    sqlx::raw_sql(
        "CREATE FUNCTION test_refuse_audit() RETURNS TRIGGER LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'the audit row cannot be written'; END $$; \
         CREATE TRIGGER test_refuse_audit BEFORE INSERT ON audit_events \
         FOR EACH ROW EXECUTE FUNCTION test_refuse_audit()",
    )
    .execute(db)
    .await?;
    Ok(())
}
