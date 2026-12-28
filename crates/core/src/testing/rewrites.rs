use acloud_base::secret::unix_now;
use sqlx::PgPool;

use crate::Result;

pub async fn finished(db: &PgPool, person: i64, bytes: i64, seconds_ago: i64) -> Result<()> {
    let written_at = unix_now() - seconds_ago;
    sqlx::query("INSERT INTO plugin_rewrites (person_id, bytes, written_at) VALUES ($1, $2, $3)")
        .bind(person)
        .bind(bytes)
        .bind(written_at)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn running(db: &PgPool, person: i64, renewed_seconds_ago: i64) -> Result<()> {
    let renewed_at = unix_now() - renewed_seconds_ago;
    sqlx::query(
        "INSERT INTO plugin_rewrites (person_id, bytes, written_at, renewed_at)
         VALUES ($1, 1, $2, $2)",
    )
    .bind(person)
    .bind(renewed_at)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn counted(db: &PgPool, person: i64) -> Result<Vec<i64>> {
    Ok(
        sqlx::query_scalar("SELECT bytes FROM plugin_rewrites WHERE person_id = $1 ORDER BY id")
            .bind(person)
            .fetch_all(db)
            .await?,
    )
}

pub async fn ended(db: &PgPool, person: i64) -> Result<()> {
    sqlx::query("UPDATE plugin_rewrites SET renewed_at = NULL WHERE person_id = $1")
        .bind(person)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn held(db: &PgPool) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity a
         WHERE a.datname = current_database() AND a.pid <> pg_backend_pid()
           AND (a.xact_start IS NOT NULL OR EXISTS (
               SELECT 1 FROM pg_locks l WHERE l.pid = a.pid AND l.locktype = 'advisory'))",
    )
    .fetch_one(db)
    .await?)
}
