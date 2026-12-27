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
