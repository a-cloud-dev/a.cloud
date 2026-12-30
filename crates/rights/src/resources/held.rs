use acloud_base::secret::unix_now;
use sqlx::PgConnection;

use super::left::Left;
use crate::Result;

const HOLD: &str = "UPDATE plugin_resources_left l SET held_at = $4 FROM plugin_resources r
    WHERE r.number = l.number AND l.person = $1
      AND (r.tenant, r.plugin_id) = ($2, $3) AND r.owner_id IS NULL AND l.held_at IS NULL";
const TOLD_AGAIN: &str = "UPDATE plugin_resources_left l SET told_again_at = $4
    FROM plugin_resources r
    WHERE r.number = l.number AND l.person = $1
      AND (r.tenant, r.plugin_id) = ($2, $3) AND l.held_at IS NOT NULL";
const ANSWERED: &str = "UPDATE plugin_resources_left l SET held_at = NULL, told_again_at = NULL
    FROM plugin_resources r
    WHERE r.number = l.number AND l.person = $1
      AND (r.tenant, r.plugin_id) = ($2, $3) AND l.held_at IS NOT NULL";
const LOCK: &str = "SELECT 1 FROM plugin_resources WHERE number = $1 FOR UPDATE";
const KEEP_UNANSWERED: &str = concat!(
    "WITH unanswered AS (
        UPDATE plugin_resources r SET shared = false WHERE r.number = $1 AND ",
    include_str!("../../sql/has_not_answered.sql"),
    " AND NOT EXISTS (SELECT 1 FROM plugin_resource_shares s
            WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
                  = (r.tenant, r.plugin_id, r.kind, r.resource_id))
        RETURNING r.number
    )
    INSERT INTO plugin_resources_kept (number, left_at)
    SELECT l.number, min(l.held_at) FROM unanswered JOIN plugin_resources_left l USING (number)
    GROUP BY l.number"
);

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct HeldFor {
    pub tenant: String,
    pub plugin_id: String,
    pub person: i64,
}

impl HeldFor {
    pub async fn told_again(&self, conn: &mut PgConnection, now: i64) -> Result<()> {
        sqlx::query(TOLD_AGAIN)
            .bind(self.person)
            .bind(&self.tenant)
            .bind(&self.plugin_id)
            .bind(now)
            .execute(conn)
            .await?;
        Ok(())
    }

    pub async fn answered(&self, conn: &mut PgConnection) -> Result<()> {
        sqlx::query(ANSWERED)
            .bind(self.person)
            .bind(&self.tenant)
            .bind(&self.plugin_id)
            .execute(conn)
            .await?;
        Ok(())
    }
}

impl Left<'_> {
    pub async fn hold_back(self, conn: &mut PgConnection) -> Result<()> {
        sqlx::query(HOLD)
            .bind(self.person)
            .bind(&self.by.tenant)
            .bind(&self.by.plugin)
            .bind(unix_now())
            .execute(conn)
            .await?;
        Ok(())
    }
}

pub(super) async fn keep_unanswered(
    conn: &mut PgConnection,
    number: i64,
) -> acloud_base::Result<()> {
    sqlx::query(LOCK).bind(number).execute(&mut *conn).await?;
    sqlx::query(KEEP_UNANSWERED)
        .bind(number)
        .execute(conn)
        .await?;
    Ok(())
}
