use super::{AgentCall, AgentSession, Agents, CALLS_PER_MINUTE};
use acloud_base::secret::{digest, unix_now};
use acloud_base::{Error, Result};

const WINDOW_SECONDS: i64 = 60;
const TOUCH_SECONDS: i64 = 60;
const MAX_SUMMARY: usize = 300;

impl Agents {
    pub async fn authenticate(&self, secret: &str) -> Result<AgentSession> {
        let now = unix_now();
        let found: Option<(i64, i64, String, i32)> = sqlx::query_as(
            "SELECT t.id, t.user_id, t.name, t.scopes FROM agent_tokens t JOIN users u ON u.id = t.user_id \
             WHERE t.token_hash = $1 AND t.revoked_at IS NULL AND t.expires_at > $2 \
             AND NOT u.is_disabled AND u.deleted_at IS NULL",
        )
        .bind(digest(secret).to_vec())
        .bind(now)
        .fetch_optional(&self.db)
        .await?;
        let (token_id, user_id, name, scopes) = found.ok_or(Error::Unauthorized)?;
        sqlx::query(
            "UPDATE agent_tokens SET last_used_at = $2 WHERE id = $1 AND (last_used_at IS NULL OR last_used_at < $3)",
        )
        .bind(token_id)
        .bind(now)
        .bind(now - TOUCH_SECONDS)
        .execute(&self.db)
        .await?;
        Ok(AgentSession {
            token_id,
            user_id,
            name,
            scopes,
        })
    }

    pub async fn allows(&self, session: &AgentSession, node_id: i64) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM agent_token_folders f WHERE f.token_id = $1 \
             AND (f.node_id = $2 OR node_has_ancestor($2, f.node_id))) \
             AND NOT EXISTS (WITH RECURSIVE up AS ( \
               SELECT id, parent_id, trashed_at FROM nodes WHERE id = $2 \
               UNION ALL SELECT n.id, n.parent_id, n.trashed_at FROM nodes n JOIN up ON n.id = up.parent_id) \
               SELECT 1 FROM up WHERE trashed_at IS NOT NULL)",
        )
        .bind(session.token_id)
        .bind(node_id)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn allows_below(&self, session: &AgentSession, node_id: i64) -> Result<bool> {
        let is_granted_root: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM agent_token_folders WHERE token_id = $1 AND node_id = $2)",
        )
        .bind(session.token_id)
        .bind(node_id)
        .fetch_one(&self.db)
        .await?;
        Ok(!is_granted_root && self.allows(session, node_id).await?)
    }

    pub async fn prune_calls(&self, older_than: i64) -> Result<u64> {
        let removed = sqlx::query("DELETE FROM agent_calls WHERE created_at < $1")
            .bind(older_than)
            .execute(&self.db)
            .await?;
        Ok(removed.rows_affected())
    }

    pub async fn roots(&self, session: &AgentSession) -> Result<Vec<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT node_id FROM agent_token_folders WHERE token_id = $1 ORDER BY node_id",
        )
        .bind(session.token_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn is_over_limit(&self, session: &AgentSession) -> Result<bool> {
        let recent: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM agent_calls WHERE token_id = $1 AND created_at > $2",
        )
        .bind(session.token_id)
        .bind(unix_now() - WINDOW_SECONDS)
        .fetch_one(&self.db)
        .await?;
        Ok(recent >= CALLS_PER_MINUTE)
    }

    pub async fn record(
        &self,
        session: &AgentSession,
        tool: &str,
        summary: &str,
        outcome: &str,
    ) -> Result<()> {
        let summary: String = summary.chars().take(MAX_SUMMARY).collect();
        sqlx::query(
            "INSERT INTO agent_calls (token_id, user_id, agent_name, tool, summary, outcome, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(session.token_id)
        .bind(session.user_id)
        .bind(&session.name)
        .bind(tool)
        .bind(summary)
        .bind(outcome)
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn calls(&self, user_id: i64, limit: i64) -> Result<Vec<AgentCall>> {
        Ok(sqlx::query_as(
            "SELECT id, agent_name, tool, summary, outcome, created_at FROM agent_calls \
             WHERE user_id = $1 ORDER BY id DESC LIMIT $2",
        )
        .bind(user_id)
        .bind(limit.clamp(1, 200))
        .fetch_all(&self.db)
        .await?)
    }
}
