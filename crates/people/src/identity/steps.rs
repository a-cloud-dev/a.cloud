use serde::Serialize;
use serde::de::DeserializeOwned;
use sqlx::PgPool;
use sqlx::types::Json;

use acloud_base::Result;
use acloud_base::secret::{digest, random_token, unix_now};

const TOKEN_LENGTH: usize = 40;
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
        user_id: Option<i64>,
        content: &(impl Serialize + Sync),
    ) -> Result<String> {
        let token = random_token(TOKEN_LENGTH);
        let now = unix_now();
        sqlx::query("DELETE FROM sign_in_steps WHERE expires_at < $1")
            .bind(now)
            .execute(&self.db)
            .await?;
        sqlx::query(
            "INSERT INTO sign_in_steps (token_hash, kind, user_id, content, expires_at)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(digest(&token).as_slice())
        .bind(step.name())
        .bind(user_id)
        .bind(Json(content))
        .bind(now + step.lifetime())
        .execute(&self.db)
        .await?;
        Ok(token)
    }

    pub async fn read<T>(&self, step: Step, token: &str) -> Result<Option<T>>
    where
        T: DeserializeOwned + Send + Unpin + 'static,
    {
        let content: Option<Json<T>> = sqlx::query_scalar(
            "SELECT content FROM sign_in_steps
             WHERE token_hash = $1 AND kind = $2 AND expires_at >= $3",
        )
        .bind(digest(token).as_slice())
        .bind(step.name())
        .bind(unix_now())
        .fetch_optional(&self.db)
        .await?;
        Ok(content.map(|Json(content)| content))
    }

    pub async fn take<T>(&self, step: Step, token: &str) -> Result<Option<T>>
    where
        T: DeserializeOwned + Send + Unpin + 'static,
    {
        let content: Option<Json<T>> = sqlx::query_scalar(
            "DELETE FROM sign_in_steps
             WHERE token_hash = $1 AND kind = $2 AND expires_at >= $3 RETURNING content",
        )
        .bind(digest(token).as_slice())
        .bind(step.name())
        .bind(unix_now())
        .fetch_optional(&self.db)
        .await?;
        Ok(content.map(|Json(content)| content))
    }

    pub async fn drop(&self, token: &str) -> Result<()> {
        sqlx::query("DELETE FROM sign_in_steps WHERE token_hash = $1")
            .bind(digest(token).as_slice())
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
