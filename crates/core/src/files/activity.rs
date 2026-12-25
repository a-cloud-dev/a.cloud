use sqlx::PgConnection;

use super::Files;
use crate::Result;
use crate::secret::unix_now;

const MAX_LISTED: i64 = 100;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Activity {
    pub id: i64,
    pub actor_id: Option<i64>,
    pub actor: Option<String>,
    pub kind: String,
    pub detail: Option<String>,
    pub created_at: i64,
}

const LIST: &str =
    "SELECT a.id, a.actor_id, u.display_name AS actor, a.kind, a.detail, a.created_at
    FROM file_activity a LEFT JOIN users u ON u.id = a.actor_id
    WHERE a.node_id = $1 ORDER BY a.id DESC LIMIT $2";

pub(crate) async fn record_in(
    conn: &mut PgConnection,
    node_id: i64,
    actor: i64,
    kind: &str,
    detail: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO file_activity (node_id, actor_id, kind, detail, created_at) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(node_id)
    .bind(actor)
    .bind(kind)
    .bind(detail)
    .bind(unix_now())
    .execute(conn)
    .await?;

    Ok(())
}

impl Files {
    pub(crate) async fn record(
        &self,
        node_id: i64,
        actor: i64,
        kind: &str,
        detail: Option<&str>,
    ) -> Result<()> {
        record_in(&mut *self.db.acquire().await?, node_id, actor, kind, detail).await
    }

    pub async fn activity(&self, user_id: i64, node_id: i64) -> Result<Vec<Activity>> {
        self.require_readable(user_id, node_id).await?;

        Ok(sqlx::query_as(LIST)
            .bind(node_id)
            .bind(MAX_LISTED)
            .fetch_all(&self.db)
            .await?)
    }
}
