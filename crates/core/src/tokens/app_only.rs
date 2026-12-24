use super::{TOKEN_LENGTH, Tokens};
use crate::attempts::address_key;
use crate::secret::{digest, unix_now};
use crate::users::User;
use crate::{Error, Result};

impl Tokens {
    pub async fn authenticate_app_token(
        &self,
        login: &str,
        secret: &str,
        client: &str,
    ) -> Result<(User, i64)> {
        let place = format!("addr|{}", address_key(client));
        let sprayed = self.spray.reserve(&place).await?;
        let reservation = self.attempts.reserve_login(client, login).await?;
        let (user_id, token_id) = self
            .claim_token(login, secret, client)
            .await?
            .ok_or(Error::Unauthorized)?;
        let user = self.users.find(user_id).await?;
        self.attempts.refund(&reservation).await?;
        self.spray.release(&sprayed).await?;
        Ok((user, token_id))
    }

    pub async fn is_app_token_active(&self, user_id: i64, token_id: i64) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM app_tokens t JOIN users u ON u.id = t.user_id \
             WHERE t.id = $1 AND t.user_id = $2 AND NOT u.is_disabled)",
        )
        .bind(token_id)
        .bind(user_id)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn withdrawn_app_tokens(&self, token_ids: &[i64]) -> Result<Vec<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT id FROM unnest($1::bigint[]) AS id WHERE NOT EXISTS (
                 SELECT 1 FROM app_tokens t JOIN users u ON u.id = t.user_id
                 WHERE t.id = id.id AND NOT u.is_disabled)",
        )
        .bind(token_ids)
        .fetch_all(&self.db)
        .await?)
    }

    async fn claim_token(
        &self,
        login: &str,
        secret: &str,
        client: &str,
    ) -> Result<Option<(i64, i64)>> {
        if secret.len() != TOKEN_LENGTH {
            return Ok(None);
        }
        Ok(sqlx::query_as(
            "UPDATE app_tokens SET last_used_at = $3, last_ip = $4 FROM users \
             WHERE token_hash = $1 AND users.id = user_id AND NOT is_disabled \
               AND (lower(username) = lower($2) OR (email_confirmed AND lower(email) = lower($2))) \
             RETURNING users.id, app_tokens.id",
        )
        .bind(digest(secret).as_slice())
        .bind(login)
        .bind(unix_now())
        .bind(client.chars().take(64).collect::<String>())
        .fetch_optional(&self.db)
        .await?)
    }
}
