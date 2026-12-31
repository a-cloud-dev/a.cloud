use serde_json::Value;
use sqlx::{PgConnection, PgPool};

use crate::Result;
use crate::secret::random_token;

const LIFETIME_SECONDS: i64 = 600;
const MAX_PER_PERSON: i64 = 16;
const TOKEN_LENGTH: usize = 24;

pub const FORGET: &str = "DELETE FROM assistant_confirmations WHERE app = $1";
const FORGET_EXPIRED: &str = "DELETE FROM assistant_confirmations
    WHERE created_at <= extract(epoch FROM now()) - $1";
const FORGET_OLD: &str = "DELETE FROM assistant_confirmations
    WHERE created_at <= extract(epoch FROM now()) - $2
       OR token IN (SELECT token FROM assistant_confirmations WHERE user_id = $1
                    ORDER BY created_at DESC, token OFFSET $3)";
const KEEP: &str = "INSERT INTO assistant_confirmations
        (token, user_id, tool, app, arguments, created_at)
    VALUES ($1, $2, $3, $4, $5, extract(epoch FROM now())::bigint)";
const TAKE: &str = "DELETE FROM assistant_confirmations
    WHERE token = $1 AND user_id = $2 AND created_at > extract(epoch FROM now()) - $3
    RETURNING tool, app, arguments";

#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct Unconfirmed {
    pub tool: String,
    pub app: String,
    pub arguments: Value,
}

pub async fn forget_app(c: &mut PgConnection, app: &str) -> Result<()> {
    sqlx::query(FORGET).bind(app).execute(c).await?;
    Ok(())
}

#[derive(Clone)]
pub struct Confirmations {
    db: PgPool,
}

impl Confirmations {
    pub(crate) const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn keep(&self, person: i64, call: &Unconfirmed) -> Result<String> {
        let token = random_token(TOKEN_LENGTH);
        let mut tx = self.db.begin().await?;
        sqlx::query(FORGET_OLD)
            .bind(person)
            .bind(LIFETIME_SECONDS)
            .bind(MAX_PER_PERSON - 1)
            .execute(&mut *tx)
            .await?;
        sqlx::query(KEEP)
            .bind(&token)
            .bind(person)
            .bind(&call.tool)
            .bind(&call.app)
            .bind(&call.arguments)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(token)
    }

    pub async fn forget_expired(&self) -> Result<u64> {
        let forgotten = sqlx::query(FORGET_EXPIRED).bind(LIFETIME_SECONDS);
        Ok(forgotten.execute(&self.db).await?.rows_affected())
    }

    pub async fn take(&self, person: i64, token: &str) -> Result<Option<Unconfirmed>> {
        Ok(sqlx::query_as(TAKE)
            .bind(token)
            .bind(person)
            .bind(LIFETIME_SECONDS)
            .fetch_optional(&self.db)
            .await?)
    }
}
