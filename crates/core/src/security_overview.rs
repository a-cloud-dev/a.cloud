use acloud_base::passwords::{MAX_MINIMUM_LENGTH, MIN_FLOOR_LENGTH, MINIMUM_KEY, minimum_length};
use acloud_base::rights::advance;
use acloud_base::{Db, set_settings};
use sqlx::PgPool;

use crate::Result;
pub use acloud_people::sessions::end_everyone_except;
pub use acloud_people::tokens::{EndedAccess, revoke_tokens_of};

const TOP: i64 = 10;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct SessionUsage {
    pub id: i64,
    pub display_name: String,
    pub sessions: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct TokenUsage {
    pub id: i64,
    pub display_name: String,
    pub app_passwords: i64,
    pub agent_tokens: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overview {
    pub password_min_length: usize,
    pub total_sessions: i64,
    pub session_users: Vec<SessionUsage>,
    pub token_users: Vec<TokenUsage>,
}

pub async fn set_password_min_length(db: &PgPool, length: i64) -> Result<()> {
    let length = usize::try_from(length)
        .ok()
        .filter(|length| (MIN_FLOOR_LENGTH..=MAX_MINIMUM_LENGTH).contains(length))
        .ok_or_else(|| {
            crate::Error::invalid(
                "minLength",
                format!("use a length from {MIN_FLOOR_LENGTH} to {MAX_MINIMUM_LENGTH}"),
            )
        })?;
    let mut tx = Db::new(db.clone()).begin();
    set_settings(&mut tx, &[(MINIMUM_KEY, Some(&length.to_string()))]).await?;
    advance(tx.conn().await?).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn overview(db: &PgPool) -> Result<Overview> {
    let session_users = sqlx::query_as(
        "SELECT u.id, u.display_name, count(*)::bigint AS sessions
         FROM login_sessions s JOIN users u ON u.id = s.user_id
         GROUP BY u.id ORDER BY count(*) DESC, u.id LIMIT $1",
    )
    .bind(TOP)
    .fetch_all(db)
    .await?;
    let total_sessions = sqlx::query_scalar("SELECT count(*) FROM login_sessions")
        .fetch_one(db)
        .await?;
    let token_users = sqlx::query_as(
        "SELECT u.id, u.display_name,
                (SELECT count(*) FROM app_tokens a WHERE a.user_id = u.id)::bigint AS app_passwords,
                (SELECT count(*) FROM agent_tokens g WHERE g.user_id = u.id AND g.revoked_at IS NULL)::bigint AS agent_tokens
         FROM users u WHERE NOT u.is_team AND u.deleted_at IS NULL
           AND (EXISTS (SELECT 1 FROM app_tokens a WHERE a.user_id = u.id)
             OR EXISTS (SELECT 1 FROM agent_tokens g WHERE g.user_id = u.id AND g.revoked_at IS NULL))
         ORDER BY u.display_name, u.id LIMIT 100",
    )
    .fetch_all(db)
    .await?;
    Ok(Overview {
        password_min_length: minimum_length(&mut *db.acquire().await?).await?,
        total_sessions,
        session_users,
        token_users,
    })
}
