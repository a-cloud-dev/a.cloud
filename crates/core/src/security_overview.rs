use acloud_base::{Db, set_settings, settings};
use sqlx::{PgConnection, PgPool};

use crate::Result;
use crate::identity::end_what_remembers;
use acloud_base::rights::commit_rights;
use acloud_people::passwords::{self, MAX_MINIMUM_LENGTH, MIN_FLOOR_LENGTH};

const TOP: i64 = 10;
const LENGTH_KEY: &str = "password_min_length";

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

pub async fn load_password_policy(db: &PgPool) -> Result<()> {
    let mut conn = db.acquire().await?;
    if let Some(length) = settings(&mut conn, &[LENGTH_KEY])
        .await?
        .get(LENGTH_KEY)
        .and_then(|text| text.trim().parse().ok())
    {
        passwords::set_minimum_length(length);
    }
    Ok(())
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
    set_settings(&mut tx, &[(LENGTH_KEY, Some(&length.to_string()))]).await?;
    tx.commit().await?;
    passwords::set_minimum_length(length);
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
        password_min_length: passwords::minimum_length(),
        total_sessions,
        session_users,
        token_users,
    })
}

pub async fn end_everyone_except(db: &PgPool, keep_user: i64) -> Result<u64> {
    let mut tx = db.begin().await?;
    let people: Vec<i64> = sqlx::query_scalar("SELECT id FROM users WHERE id <> $1 ORDER BY id")
        .bind(keep_user)
        .fetch_all(&mut *tx)
        .await?;
    end_what_remembers(&mut tx, &people).await?;
    let removed = sqlx::query("DELETE FROM login_sessions WHERE user_id <> $1")
        .bind(keep_user)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(removed.rows_affected())
}

pub async fn revoke_tokens_of(db: &PgPool, user_id: i64) -> Result<u64> {
    let mut tx = db.begin().await?;
    let ended = end_access_of(&mut tx, user_id).await?;
    commit_rights(tx).await?;
    Ok(ended.app_passwords + ended.agent_tokens)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EndedAccess {
    pub app_passwords: u64,
    pub agent_tokens: u64,
}

pub(crate) async fn end_access_of(tx: &mut PgConnection, user_id: i64) -> Result<EndedAccess> {
    let apps = sqlx::query("DELETE FROM app_tokens WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let agents = sqlx::query("UPDATE agent_tokens SET revoked_at = extract(epoch FROM now())::bigint WHERE user_id = $1 AND revoked_at IS NULL")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    Ok(EndedAccess {
        app_passwords: apps.rows_affected(),
        agent_tokens: agents.rows_affected(),
    })
}
