use sqlx::PgPool;

use acloud_base::Result;
use acloud_base::secret::unix_now;

#[derive(Clone)]
pub struct Devices {
    db: PgPool,
}

impl Devices {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn is_new(&self, user_id: i64, user_agent: &str) -> Result<bool> {
        let fingerprint = blake3::hash(user_agent.trim().to_lowercase().as_bytes());
        let had_any: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM known_devices WHERE user_id = $1)")
                .bind(user_id)
                .fetch_one(&self.db)
                .await?;
        let inserted = sqlx::query(
            "INSERT INTO known_devices (user_id, fingerprint, first_seen_at) VALUES ($1, $2, $3)
             ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(fingerprint.as_bytes().as_slice())
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        Ok(had_any && inserted.rows_affected() > 0)
    }
}
