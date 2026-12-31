use sqlx::PgPool;

use crate::Result;

const SEEN: &str = "UPDATE page_files SET seen_at = extract(epoch FROM now())::bigint
    WHERE name = ANY($1) RETURNING name";
const KEEP: &str = "INSERT INTO page_files (name, content, seen_at)
    VALUES ($1, $2, extract(epoch FROM now())::bigint) ON CONFLICT (name) DO NOTHING";
const FIND: &str = "SELECT name, content FROM page_files WHERE name = ANY($1)
    ORDER BY array_position($1, name) LIMIT 1";
const FORGET: &str = "DELETE FROM page_files
    WHERE seen_at < extract(epoch FROM now())::bigint - $1";
const KEPT_SECONDS: i64 = 7 * 86_400;

#[derive(Clone)]
pub struct PageFiles {
    db: PgPool,
}

impl PageFiles {
    pub(crate) const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn missing(&self, names: Vec<String>) -> Result<Vec<String>> {
        let known: Vec<String> = sqlx::query_scalar(SEEN)
            .bind(&names)
            .fetch_all(&self.db)
            .await?;
        let known: std::collections::HashSet<String> = known.into_iter().collect();
        Ok(names
            .into_iter()
            .filter(|name| !known.contains(name))
            .collect())
    }

    pub async fn keep(&self, name: &str, content: &[u8]) -> Result<()> {
        sqlx::query(KEEP)
            .bind(name)
            .bind(content)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn first_of(&self, names: &[String]) -> Result<Option<(String, Vec<u8>)>> {
        Ok(sqlx::query_as(FIND)
            .bind(names)
            .fetch_optional(&self.db)
            .await?)
    }

    pub async fn forget_unused(&self) -> Result<u64> {
        let forgotten = sqlx::query(FORGET)
            .bind(KEPT_SECONDS)
            .execute(&self.db)
            .await?;
        Ok(forgotten.rows_affected())
    }
}
