use std::collections::HashSet;

use super::reach::{inside, roots};
use super::{AgentCall, AgentSession, Agents, CALLS_PER_MINUTE};
use acloud_base::secret::{digest, unix_now};
use acloud_base::{Attempts, Db, Error, Result};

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
        let mut c = self.db.acquire().await?;
        let inside = inside(&mut c, session.token_id, &[node_id]).await?;
        Ok(inside.contains(&node_id))
    }

    pub async fn allowed_among(
        &self,
        session: &AgentSession,
        nodes: &[i64],
    ) -> Result<HashSet<i64>> {
        inside(&mut *self.db.acquire().await?, session.token_id, nodes).await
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
        roots(&mut *self.db.acquire().await?, session.token_id).await
    }

    pub async fn take_call(&self, db: &Db, session: &AgentSession) -> Result<()> {
        let key = format!("agent|{}", session.token_id);
        Attempts::new(CALLS_PER_MINUTE, WINDOW_SECONDS)
            .count(db, &key)
            .await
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
