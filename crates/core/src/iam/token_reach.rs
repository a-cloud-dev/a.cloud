use std::collections::HashMap;

use acloud_files::Permissions;
use sqlx::PgConnection;

use crate::Result;
use crate::agents::WRITE;
use crate::secret::unix_now;

const SCOPES: &str = "SELECT t.id, t.scopes
    FROM unnest($1::bigint[], $2::bigint[]) AS asked(token, person)
    JOIN agent_tokens t ON t.id = asked.token AND t.user_id = asked.person
    JOIN users u ON u.id = t.user_id
    WHERE t.revoked_at IS NULL AND t.expires_at > $3
      AND NOT u.is_disabled AND u.deleted_at IS NULL";

pub(crate) async fn token_reach(
    c: &mut PgConnection,
    tokens: &[(i64, i64)],
) -> Result<HashMap<i64, i32>> {
    let rows: Vec<(i64, i32)> = sqlx::query_as(SCOPES)
        .bind(tokens.iter().map(|(_, token)| *token).collect::<Vec<_>>())
        .bind(tokens.iter().map(|(person, _)| *person).collect::<Vec<_>>())
        .bind(unix_now())
        .fetch_all(c)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(token, scopes)| (token, in_reach(scopes)))
        .collect())
}

const fn in_reach(scopes: i32) -> i32 {
    if scopes & WRITE != 0 {
        !0
    } else {
        Permissions::READ.bits()
    }
}
