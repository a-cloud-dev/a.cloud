use acloud_base::Result;
use acloud_base::secret::unix_now;
use sqlx::PgConnection;

use crate::Search;

const GRACE_SECONDS: i64 = 3600;
const SWEPT: u64 = 1000;
const MAX_SWEEPS: usize = 100;
const KEPT: &str = "SELECT body FROM search_extract_cache WHERE blob = $1";
const KEEP: &str = "INSERT INTO search_extract_cache (blob, body, extracted_at) VALUES ($1, $2, $3)
    ON CONFLICT (blob) DO NOTHING";
const SWEEP: &str = "DELETE FROM search_extract_cache WHERE blob IN (
    SELECT c.blob FROM search_extract_cache c
    WHERE NOT EXISTS (SELECT 1 FROM search_doc d WHERE d.content_key = c.blob)
      AND c.extracted_at < $1
    LIMIT $2 FOR UPDATE SKIP LOCKED)";

pub async fn kept_text(c: &mut PgConnection, key: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(KEPT).bind(key).fetch_optional(c).await?)
}

pub async fn keep_text(c: &mut PgConnection, key: &str, text: &str) -> Result<()> {
    sqlx::query(KEEP)
        .bind(key)
        .bind(text)
        .bind(unix_now())
        .execute(c)
        .await?;
    Ok(())
}

impl Search {
    pub async fn sweep(&self) -> Result<u64> {
        let mut total = 0;
        for _ in 0..MAX_SWEEPS {
            let swept = sqlx::query(SWEEP)
                .bind(unix_now() - GRACE_SECONDS)
                .bind(SWEPT.cast_signed())
                .execute(&mut *self.db.connection().await?)
                .await?
                .rows_affected();
            total += swept;
            if swept < SWEPT {
                break;
            }
        }
        Ok(total)
    }
}
