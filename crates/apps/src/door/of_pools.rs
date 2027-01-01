use acloud_people::By;
use acloud_people::managers::Ability;
use sqlx::PgConnection;

use super::super::error::ComponentError;
use super::{Entered, Found, decide, lock};

const POOL: &str = "SELECT p.name AS id, p.name, m.manager_id, m.set_name,
        NULL::bigint AS stopped_at, NULL AS stopped_by, NULL AS stopped_what, NULL AS stopped_why
    FROM app_pools p LEFT JOIN app_pool_management m ON m.pool = p.name WHERE p.name = $1";
const HOLD: &str = "INSERT INTO app_pool_management (pool, manager_id, set_name, since)
    VALUES ($1, $2, $3, $4) ON CONFLICT (pool) DO NOTHING";
const ENDED: &str = "SELECT allowed_at IS NOT NULL FROM app_pool_management_ended
    WHERE pool = $1 AND manager_id = $2";
const BEGIN_AGAIN: &str =
    "DELETE FROM app_pool_management_ended WHERE pool = $1 AND manager_id = $2";

pub(crate) async fn found_pool(
    c: &mut PgConnection,
    pool: &str,
) -> acloud_base::Result<Option<Found>> {
    Ok(sqlx::query_as(POOL).bind(pool).fetch_optional(c).await?)
}

pub(crate) async fn enter_pool<'a>(
    c: &mut PgConnection,
    pool: &str,
    by: &'a By<'_>,
) -> Result<Entered<'a>, ComponentError> {
    let managing = by.managing(c, Ability::WritePools).await?;
    lock(c).await?;
    let entered = Entered {
        by: managing.by,
        reach: managing.reach,
    };
    entered.require_pool(c, pool).await?;
    Ok(entered)
}

impl Entered<'_> {
    pub(crate) async fn require_pool(
        &self,
        c: &mut PgConnection,
        pool: &str,
    ) -> Result<(), ComponentError> {
        let found = found_pool(c, pool).await?;
        decide(found.as_ref(), self.reach.as_ref())?;
        if found.is_none() && self.ended_pool(c, pool).await? == Some(false) {
            let name = pool.to_owned();
            return Err(ComponentError::NeedsAllowance { name });
        }
        Ok(())
    }

    async fn ended_pool(
        &self,
        c: &mut PgConnection,
        pool: &str,
    ) -> acloud_base::Result<Option<bool>> {
        let Some(reach) = &self.reach else {
            return Ok(None);
        };
        Ok(sqlx::query_scalar(ENDED)
            .bind(pool)
            .bind(&reach.manager)
            .fetch_optional(c)
            .await?)
    }

    pub(crate) async fn require_pool_takeover(
        &self,
        c: &mut PgConnection,
        pool: &str,
    ) -> Result<(), ComponentError> {
        let name = pool.to_owned();
        match self.ended_pool(c, pool).await? {
            Some(true) => Ok(()),
            Some(false) => Err(ComponentError::NeedsAllowance { name }),
            None => self.require_takeover_of(name),
        }
    }

    pub(crate) async fn hold_pool(
        &self,
        c: &mut PgConnection,
        pool: &str,
    ) -> Result<(), ComponentError> {
        self.held(c, HOLD, pool).await?;
        if let Some(reach) = &self.reach {
            sqlx::query(BEGIN_AGAIN)
                .bind(pool)
                .bind(&reach.manager)
                .execute(c)
                .await?;
        }
        Ok(())
    }
}
