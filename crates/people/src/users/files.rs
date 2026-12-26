use sqlx::PgConnection;

use acloud_base::Result;

const MOVE: &str = include_str!("../../sql/move_file_counts.sql");

pub async fn move_file_counts(
    c: &mut PgConnection,
    to: i64,
    from: i64,
    nodes: i64,
    version_bytes: i64,
) -> Result<()> {
    sqlx::query(MOVE)
        .bind(to)
        .bind(from)
        .bind(nodes)
        .bind(version_bytes)
        .execute(c)
        .await?;
    Ok(())
}
