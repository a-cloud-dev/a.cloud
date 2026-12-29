use serde::Serialize;
use serde::de::DeserializeOwned;
use sqlx::PgPool;
use sqlx::types::Json;

use acloud_base::Result;
use acloud_base::secret::{digest, unix_now};

const FIVE_MINUTES: i64 = 300;
const TEN_MINUTES: i64 = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    SecondFactor,
    PasskeySignIn,
    PasskeySecondFactor,
    PasskeyConfirmation,
    PasskeyRegistration,
    Provider,
    ProviderLink,
}

impl Step {
    pub const fn name(self) -> &'static str {
        match self {
            Self::SecondFactor => "second_factor",
            Self::PasskeySignIn => "passkey_sign_in",
            Self::PasskeySecondFactor => "passkey_second_factor",
            Self::PasskeyConfirmation => "passkey_confirmation",
            Self::PasskeyRegistration => "passkey_registration",
            Self::Provider => "provider",
            Self::ProviderLink => "provider_link",
        }
    }

    const fn lifetime(self) -> i64 {
        match self {
            Self::PasskeySignIn
            | Self::PasskeySecondFactor
            | Self::PasskeyConfirmation
            | Self::PasskeyRegistration => FIVE_MINUTES,
            Self::SecondFactor | Self::Provider | Self::ProviderLink => TEN_MINUTES,
        }
    }
}

fn place(step: Step, session: &str) -> Vec<u8> {
    digest(&format!("{}:{session}", step.name())).to_vec()
}

#[derive(Clone)]
pub struct Steps {
    db: PgPool,
}

impl Steps {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn begin(
        &self,
        step: Step,
        session: &str,
        user_id: Option<i64>,
        content: &(impl Serialize + Sync),
    ) -> Result<()> {
        let now = unix_now();
        sqlx::query("DELETE FROM sign_in_steps WHERE expires_at < $1")
            .bind(now)
            .execute(&self.db)
            .await?;
        sqlx::query(
            "INSERT INTO sign_in_steps (token_hash, kind, user_id, content, expires_at)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (token_hash) DO UPDATE
             SET user_id = excluded.user_id, content = excluded.content,
                 expires_at = excluded.expires_at",
        )
        .bind(place(step, session))
        .bind(step.name())
        .bind(user_id)
        .bind(Json(content))
        .bind(now + step.lifetime())
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn read<T>(&self, step: Step, session: &str) -> Result<Option<T>>
    where
        T: DeserializeOwned + Send + Unpin + 'static,
    {
        let content: Option<Json<T>> = sqlx::query_scalar(
            "SELECT content FROM sign_in_steps WHERE token_hash = $1 AND expires_at >= $2",
        )
        .bind(place(step, session))
        .bind(unix_now())
        .fetch_optional(&self.db)
        .await?;
        Ok(content.map(|Json(content)| content))
    }

    pub async fn take<T>(&self, step: Step, session: &str) -> Result<Option<T>>
    where
        T: DeserializeOwned + Send + Unpin + 'static,
    {
        self.taken(step, session, None).await
    }

    pub async fn take_of<T>(&self, step: Step, session: &str, user_id: i64) -> Result<Option<T>>
    where
        T: DeserializeOwned + Send + Unpin + 'static,
    {
        self.taken(step, session, Some(user_id)).await
    }

    async fn taken<T>(&self, step: Step, session: &str, of: Option<i64>) -> Result<Option<T>>
    where
        T: DeserializeOwned + Send + Unpin + 'static,
    {
        let content: Option<Json<T>> = sqlx::query_scalar(
            "DELETE FROM sign_in_steps
             WHERE token_hash = $1 AND expires_at >= $2 AND ($3::bigint IS NULL OR user_id = $3)
             RETURNING content",
        )
        .bind(place(step, session))
        .bind(unix_now())
        .bind(of)
        .fetch_optional(&self.db)
        .await?;
        Ok(content.map(|Json(content)| content))
    }

    pub async fn follow(&self, step: Step, before: &str, after: &str) -> Result<()> {
        sqlx::query("UPDATE sign_in_steps SET token_hash = $2 WHERE token_hash = $1")
            .bind(place(step, before))
            .bind(place(step, after))
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn drop(&self, step: Step, session: &str) -> Result<()> {
        sqlx::query("DELETE FROM sign_in_steps WHERE token_hash = $1")
            .bind(place(step, session))
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
