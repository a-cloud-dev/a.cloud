use sqlx::PgConnection;

use super::hash;
use acloud_base::Result;

#[derive(sqlx::FromRow)]
pub(crate) struct Held {
    user_id: i64,
    token_hash: Vec<u8>,
    method: String,
    ip: String,
    user_agent: String,
    created_at: i64,
    last_seen_at: i64,
    provider_id: Option<i64>,
    issuer: Option<String>,
    subject: Option<String>,
    provider_sid: Option<String>,
    id_token_sealed: Option<String>,
}

pub(crate) async fn hold(
    c: &mut PgConnection,
    person: i64,
    token: Option<&str>,
) -> Result<Option<Held>> {
    let Some(token) = token else {
        return Ok(None);
    };
    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(person)
        .execute(&mut *c)
        .await?;
    Ok(sqlx::query_as(
        "SELECT user_id, token_hash, method, ip, user_agent, created_at, last_seen_at,
                provider_id, issuer, subject, provider_sid, id_token_sealed
         FROM login_sessions WHERE token_hash = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(hash(token).as_slice())
    .bind(person)
    .fetch_optional(c)
    .await?)
}

pub(crate) async fn put_back(c: &mut PgConnection, held: Option<Held>) -> Result<()> {
    let Some(held) = held else {
        return Ok(());
    };
    sqlx::query("DELETE FROM ended_sign_ins WHERE token_hash = $1")
        .bind(held.token_hash.as_slice())
        .execute(&mut *c)
        .await?;
    sqlx::query(
        "INSERT INTO login_sessions
           (user_id, token_hash, method, ip, user_agent, created_at, last_seen_at,
            provider_id, issuer, subject, provider_sid, id_token_sealed)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         ON CONFLICT (token_hash) DO NOTHING",
    )
    .bind(held.user_id)
    .bind(held.token_hash)
    .bind(held.method)
    .bind(held.ip)
    .bind(held.user_agent)
    .bind(held.created_at)
    .bind(held.last_seen_at)
    .bind(held.provider_id)
    .bind(held.issuer)
    .bind(held.subject)
    .bind(held.provider_sid)
    .bind(held.id_token_sealed)
    .execute(c)
    .await?;
    Ok(())
}
