use sqlx::PgPool;

use crate::Result;

pub async fn upload_caps(db: &PgPool) -> Result<Vec<(String, Option<i64>)>> {
    Ok(
        sqlx::query_as("SELECT name, cap FROM open_uploads ORDER BY name")
            .fetch_all(db)
            .await?,
    )
}
