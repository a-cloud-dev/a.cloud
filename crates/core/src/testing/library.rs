use sqlx::PgPool;

use crate::Result;

pub async fn every_fourth_a_picture(
    db: &PgPool,
    folder: i64,
    many: i64,
    newest: i64,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
         SELECT p.owner_id, p.id, 'n' || g, FALSE, 1, CASE WHEN g % 4 = 0 THEN 'image/png' ELSE 'text/plain' END,
                repeat('a', 64), 'e', $3 - g, $3
         FROM nodes p, generate_series(1, $2) AS g WHERE p.id = $1",
    )
    .bind(folder)
    .bind(many)
    .bind(newest)
    .execute(db)
    .await?;
    Ok(())
}
