use sqlx::{PgConnection, PgPool};

use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

const MAX_MESSAGE: usize = 400;
const FORGET_PERSON: &str = "DELETE FROM notices WHERE id = ANY(ARRAY(
    SELECT id FROM notices WHERE user_id = $1 LIMIT $2))";

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Notice {
    pub id: i64,
    pub kind: String,
    pub message: String,
    pub created_at: i64,
    pub read_at: Option<i64>,
}

pub async fn forget_notices(c: &mut PgConnection, person: i64, most: i64) -> Result<bool> {
    let forgotten = sqlx::query(FORGET_PERSON)
        .bind(person)
        .bind(most)
        .execute(c)
        .await?;
    Ok(forgotten.rows_affected() == 0)
}

#[derive(Clone)]
pub struct Notices {
    db: PgPool,
}

impl Notices {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn create(&self, user_id: i64, kind: &str, message: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO notices (user_id, kind, message, created_at) VALUES ($1, $2, $3, $4)",
        )
        .bind(user_id)
        .bind(kind)
        .bind(message.chars().take(MAX_MESSAGE).collect::<String>())
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn list(&self, user_id: i64, limit: i64) -> Result<Vec<Notice>> {
        Ok(sqlx::query_as(
            "SELECT id, kind, message, created_at, read_at FROM notices
             WHERE user_id = $1 ORDER BY id DESC LIMIT $2",
        )
        .bind(user_id)
        .bind(limit.clamp(1, 100))
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn unread(&self, user_id: i64) -> Result<i64> {
        Ok(sqlx::query_scalar(
            "SELECT count(*) FROM notices WHERE user_id = $1 AND read_at IS NULL",
        )
        .bind(user_id)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn mark_read(&self, user_id: i64, id: i64) -> Result<()> {
        let changed = sqlx::query(
            "UPDATE notices SET read_at = $3 WHERE id = $2 AND user_id = $1 AND read_at IS NULL",
        )
        .bind(user_id)
        .bind(id)
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        if changed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub async fn mark_all_read(&self, user_id: i64) -> Result<()> {
        sqlx::query("UPDATE notices SET read_at = $2 WHERE user_id = $1 AND read_at IS NULL")
            .bind(user_id)
            .bind(unix_now())
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
