use super::Chat;
use crate::secret::{digest, random_token, unix_now};
use crate::{Error, Result};

const LOGIN_TOKEN_LENGTH: usize = 48;
const MAX_LOGIN_TOKEN_LIFETIME: i64 = 600;

impl Chat {
    pub async fn issue_login_token(&self, user_id: i64, lifetime_seconds: i64) -> Result<String> {
        let token = format!("acl_{}", random_token(LOGIN_TOKEN_LENGTH));
        let now = unix_now();
        sqlx::query("DELETE FROM chat_login_tokens WHERE expires_at < $1")
            .bind(now)
            .execute(&self.db)
            .await?;
        let inserted = sqlx::query(
            "INSERT INTO chat_login_tokens (token_hash, user_id, expires_at) \
             SELECT $1, id, $3 FROM users WHERE id = $2 AND NOT is_disabled AND NOT is_team",
        )
        .bind(digest(&token).as_slice())
        .bind(user_id)
        .bind(now + lifetime_seconds.clamp(1, MAX_LOGIN_TOKEN_LIFETIME))
        .execute(&self.db)
        .await?;
        if inserted.rows_affected() == 0 {
            return Err(Error::Unauthorized);
        }
        Ok(token)
    }

    pub async fn redeem_login_token(&self, token: &str) -> Result<i64> {
        let redeemed: Option<i64> = sqlx::query_scalar(
            "DELETE FROM chat_login_tokens t USING users u \
             WHERE t.token_hash = $1 AND t.expires_at >= $2 AND u.id = t.user_id AND NOT u.is_disabled \
             RETURNING t.user_id",
        )
        .bind(digest(token).as_slice())
        .bind(unix_now())
        .fetch_optional(&self.db)
        .await?;
        redeemed.ok_or(Error::Unauthorized)
    }

    pub async fn usernames(&self, user_ids: &[i64]) -> Result<Vec<(i64, String)>> {
        Ok(
            sqlx::query_as("SELECT id, username FROM users WHERE id = ANY($1) AND NOT is_team")
                .bind(user_ids)
                .fetch_all(&self.db)
                .await?,
        )
    }

    pub async fn user_ids_of(&self, usernames: &[String]) -> Result<Vec<(i64, String)>> {
        Ok(sqlx::query_as(
            "SELECT id, username FROM users WHERE lower(username) = ANY($1) \
             AND NOT is_team AND NOT is_disabled AND deleted_at IS NULL",
        )
        .bind(usernames)
        .fetch_all(&self.db)
        .await?)
    }
}

impl Chat {
    pub async fn block_user(&self, user_id: i64, blocked_id: i64) -> Result<()> {
        sqlx::query(
            "INSERT INTO chat_blocks (user_id, blocked_id, created_at) VALUES ($1, $2, $3) \
             ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(blocked_id)
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn unblock_user(&self, user_id: i64, blocked_id: i64) -> Result<()> {
        sqlx::query("DELETE FROM chat_blocks WHERE user_id = $1 AND blocked_id = $2")
            .bind(user_id)
            .bind(blocked_id)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn is_blocked_between(&self, user_id: i64, other_id: i64) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM chat_blocks WHERE \
             (user_id = $1 AND blocked_id = $2) OR (user_id = $2 AND blocked_id = $1))",
        )
        .bind(user_id)
        .bind(other_id)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn search_people(
        &self,
        viewer_id: i64,
        term: &str,
        limit: i64,
    ) -> Result<Vec<(i64, String, String)>> {
        Ok(sqlx::query_as(
            "SELECT u.id, u.username, u.display_name FROM users u \
             WHERE NOT u.is_team AND NOT u.is_disabled AND u.deleted_at IS NULL AND u.id <> $1 \
             AND strpos(lower(concat_ws(' ', u.username, u.display_name)), lower($2)) > 0 \
             AND NOT EXISTS (SELECT 1 FROM chat_blocks b WHERE \
               (b.user_id = $1 AND b.blocked_id = u.id) OR (b.user_id = u.id AND b.blocked_id = $1)) \
             ORDER BY lower(u.display_name), u.id LIMIT $3",
        )
        .bind(viewer_id)
        .bind(term)
        .bind(limit.clamp(1, 100))
        .fetch_all(&self.db)
        .await?)
    }
}

impl Chat {
    pub async fn room_positions(&self, room_id: &str) -> Result<Vec<(i64, i64)>> {
        Ok(sqlx::query_as(
            "SELECT stream_pos, depth FROM chat_events WHERE room_id = $1 ORDER BY stream_pos",
        )
        .bind(room_id)
        .fetch_all(&self.db)
        .await?)
    }
}

impl Chat {
    pub async fn members_among(&self, room_id: &str, candidates: &[i64]) -> Result<Vec<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT user_id FROM chat_memberships WHERE room_id = $1 AND user_id = ANY($2)",
        )
        .bind(room_id)
        .bind(candidates)
        .fetch_all(&self.db)
        .await?)
    }
}

impl Chat {
    pub async fn ended_memberships(&self, limit: i64) -> Result<Vec<(i64, String)>> {
        Ok(sqlx::query_as(
            "SELECT m.user_id, m.room_id FROM users u \
             JOIN chat_memberships m ON m.user_id = u.id AND m.membership IN ('join', 'invite') \
             WHERE u.is_disabled OR u.deleted_at IS NOT NULL \
             ORDER BY m.user_id, m.room_id LIMIT $1",
        )
        .bind(limit)
        .fetch_all(&self.db)
        .await?)
    }
}

impl Chat {
    pub async fn display_names(&self, user_ids: &[i64]) -> Result<Vec<(i64, String)>> {
        Ok(
            sqlx::query_as("SELECT id, display_name FROM users WHERE id = ANY($1) AND NOT is_team")
                .bind(user_ids)
                .fetch_all(&self.db)
                .await?,
        )
    }

    pub async fn global_account_data_of(
        &self,
        user_ids: &[i64],
        data_type: &str,
    ) -> Result<Vec<(i64, serde_json::Value)>> {
        let rows: Vec<(i64, String)> = sqlx::query_as(
            "SELECT user_id, content::text FROM chat_account_data \
             WHERE user_id = ANY($1) AND room_id = '' AND data_type = $2",
        )
        .bind(user_ids)
        .bind(data_type)
        .fetch_all(&self.db)
        .await?;
        rows.into_iter()
            .map(|(user, text)| {
                serde_json::from_str(&text)
                    .map(|value| (user, value))
                    .map_err(|error| Error::from(sqlx::Error::Decode(Box::new(error))))
            })
            .collect()
    }
}

const OPENID_LIFETIME: i64 = 3600;
const MAX_OPENID_PER_USER: i64 = 50;

impl Chat {
    pub async fn issue_openid_token(&self, user_id: i64) -> Result<(String, i64)> {
        let token = format!("aco_{}", random_token(LOGIN_TOKEN_LENGTH));
        let now = unix_now();
        sqlx::query("DELETE FROM chat_openid_tokens WHERE expires_at < $1")
            .bind(now)
            .execute(&self.db)
            .await?;
        let held: i64 =
            sqlx::query_scalar("SELECT count(*) FROM chat_openid_tokens WHERE user_id = $1")
                .bind(user_id)
                .fetch_one(&self.db)
                .await?;
        if held >= MAX_OPENID_PER_USER {
            return Err(Error::Throttled);
        }
        let inserted = sqlx::query(
            "INSERT INTO chat_openid_tokens (token_hash, user_id, expires_at) \
             SELECT $1, id, $3 FROM users WHERE id = $2 AND NOT is_disabled AND NOT is_team",
        )
        .bind(digest(&token).as_slice())
        .bind(user_id)
        .bind(now + OPENID_LIFETIME)
        .execute(&self.db)
        .await?;
        if inserted.rows_affected() == 0 {
            return Err(Error::Unauthorized);
        }
        Ok((token, OPENID_LIFETIME))
    }

    pub async fn openid_user(&self, token: &str) -> Result<i64> {
        let found: Option<i64> = sqlx::query_scalar(
            "SELECT t.user_id FROM chat_openid_tokens t JOIN users u ON u.id = t.user_id \
             WHERE t.token_hash = $1 AND t.expires_at >= $2 AND NOT u.is_disabled",
        )
        .bind(digest(token).as_slice())
        .bind(unix_now())
        .fetch_optional(&self.db)
        .await?;
        found.ok_or(Error::Unauthorized)
    }
}

pub(crate) fn localpart(address: &str) -> String {
    address
        .trim_start_matches('@')
        .split(':')
        .next()
        .unwrap_or_default()
        .to_lowercase()
}
