use super::recovery;
use crate::sessions::{hold, put_back};
use sqlx::PgPool;

use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

const MAX_NAME: usize = 60;
const MAX_PER_USER: i64 = 20;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct PasskeyRow {
    pub id: i64,
    pub name: String,
    pub credential_id: Vec<u8>,
    pub credential: String,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
}

#[derive(Clone)]
pub struct Passkeys {
    db: PgPool,
}

impl Passkeys {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn handle(&self, user_id: i64) -> Result<String> {
        Ok(sqlx::query_scalar(
            "INSERT INTO user_security (user_id) VALUES ($1)
             ON CONFLICT (user_id) DO UPDATE SET user_id = excluded.user_id
             RETURNING webauthn_handle::text",
        )
        .bind(user_id)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn user_for_handle(&self, handle: &str) -> Result<i64> {
        Ok(
            sqlx::query_scalar(
                "SELECT user_id FROM user_security WHERE webauthn_handle::text = $1",
            )
            .bind(handle)
            .fetch_one(&self.db)
            .await?,
        )
    }

    pub async fn list(&self, user_id: i64) -> Result<Vec<PasskeyRow>> {
        Ok(sqlx::query_as(
            "SELECT id, name, credential_id, credential, created_at, last_used_at
             FROM passkeys WHERE user_id = $1 ORDER BY id",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn add(
        &self,
        user_id: i64,
        credential_id: &[u8],
        name: &str,
        credential: &str,
    ) -> Result<i64> {
        self.add_staying(user_id, credential_id, name, credential, None)
            .await
    }

    pub async fn add_staying(
        &self,
        user_id: i64,
        credential_id: &[u8],
        name: &str,
        credential: &str,
        stays: Option<&str>,
    ) -> Result<i64> {
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM passkeys WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&self.db)
            .await?;
        if count >= MAX_PER_USER {
            return Err(Error::invalid("name", "too many passkeys"));
        }
        let name = match name.trim() {
            "" => "Passkey",
            name => name,
        };
        let mut tx = self.db.begin().await?;
        let held = hold(&mut tx, user_id, stays).await?;
        let added = sqlx::query_scalar(
            "INSERT INTO passkeys (user_id, credential_id, name, credential, created_at)
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(user_id)
        .bind(credential_id)
        .bind(name.chars().take(MAX_NAME).collect::<String>())
        .bind(credential)
        .bind(unix_now())
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| Error::from(error).or_exists("passkey"))?;
        put_back(&mut tx, held).await?;
        tx.commit().await?;
        Ok(added)
    }

    pub async fn record_use(
        &self,
        user_id: i64,
        credential_id: &[u8],
        credential: &str,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE passkeys SET credential = $3, last_used_at = $4
             WHERE user_id = $1 AND credential_id = $2",
        )
        .bind(user_id)
        .bind(credential_id)
        .bind(credential)
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn remove(&self, user_id: i64, id: i64) -> Result<()> {
        let removed = sqlx::query("DELETE FROM passkeys WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.db)
            .await?;
        if removed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        recovery::drop_without_factor(&self.db, user_id).await
    }
}
