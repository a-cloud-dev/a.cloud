use std::collections::HashSet;

use sqlx::PgConnection;

use acloud_base::Result;
use acloud_base::secret::unix_now;

const ROOTS: &str = "SELECT node_id FROM agent_token_folders WHERE token_id = $1 ORDER BY node_id";
const INSIDE: &str = "SELECT asked.id FROM unnest($2::bigint[]) AS asked (id)
    WHERE EXISTS (SELECT 1 FROM agent_token_folders f WHERE f.token_id = $1
                  AND (f.node_id = asked.id OR node_has_ancestor(asked.id, f.node_id)))
      AND NOT EXISTS (WITH RECURSIVE up AS (
              SELECT id, parent_id, trashed_at FROM nodes WHERE id = asked.id
              UNION ALL
              SELECT n.id, n.parent_id, n.trashed_at FROM nodes n JOIN up ON n.id = up.parent_id
          ) SELECT 1 FROM up WHERE trashed_at IS NOT NULL)";

const HELD: &str = "SELECT EXISTS (SELECT 1 FROM agent_tokens
    WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL AND expires_at > $3)";

pub async fn inside_of(
    c: &mut PgConnection,
    (token, person): (i64, i64),
    nodes: &[i64],
) -> Result<HashSet<i64>> {
    let held: bool = sqlx::query_scalar(HELD)
        .bind(token)
        .bind(person)
        .bind(unix_now())
        .fetch_one(&mut *c)
        .await?;
    if !held {
        return Ok(HashSet::new());
    }
    inside(c, token, nodes).await
}

pub async fn roots(c: &mut PgConnection, token: i64) -> Result<Vec<i64>> {
    Ok(sqlx::query_scalar(ROOTS).bind(token).fetch_all(c).await?)
}

pub async fn inside(c: &mut PgConnection, token: i64, nodes: &[i64]) -> Result<HashSet<i64>> {
    let inside = sqlx::query_scalar(INSIDE).bind(token).bind(nodes);
    Ok(inside.fetch_all(c).await?.into_iter().collect())
}
