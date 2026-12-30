use sqlx::PgConnection;

use super::left::Left;
use crate::Result;

const HOLD: &str = "UPDATE plugin_resources_left l SET is_held = true FROM plugin_resources r
    WHERE r.number = l.number AND l.person = $1
      AND (r.tenant, r.plugin_id) = ($2, $3) AND r.owner_id IS NULL AND NOT l.is_held";
const TOLD_AGAIN: &str = "UPDATE plugin_resources_left l SET told_again_at = $4
    FROM plugin_resources r
    WHERE r.number = l.number AND l.person = $1
      AND (r.tenant, r.plugin_id) = ($2, $3) AND l.is_held";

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
}

impl Left<'_> {
    pub async fn hold_back(self, conn: &mut PgConnection) -> Result<()> {
        sqlx::query(HOLD)
            .bind(self.person)
            .bind(&self.by.tenant)
            .bind(&self.by.plugin)
            .execute(conn)
            .await?;
        Ok(())
    }
}
