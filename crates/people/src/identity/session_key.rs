use std::collections::HashSet;

use sqlx::PgConnection;

use acloud_base::Result;
use acloud_base::secret::digest;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionKey([u8; 32]);

impl SessionKey {
    #[must_use]
    pub fn of(token: &str) -> Self {
        Self(digest(token))
    }
}

impl std::fmt::Debug for SessionKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SessionKey")
    }
}

pub async fn sessions_standing(
    state: &mut PgConnection,
    keys: &[&SessionKey],
) -> Result<HashSet<(i64, SessionKey)>> {
    let digests: Vec<&[u8]> = keys.iter().map(|key| key.0.as_slice()).collect();
    let found: Vec<(i64, Vec<u8>)> =
        sqlx::query_as("SELECT user_id, token_hash FROM login_sessions WHERE token_hash = ANY($1)")
            .bind(digests)
            .fetch_all(state)
            .await?;
    let known = |(user, found): (i64, Vec<u8>)| Some((user, SessionKey(found.try_into().ok()?)));
    Ok(found.into_iter().filter_map(known).collect())
}
