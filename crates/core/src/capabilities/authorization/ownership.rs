use serde_json::json;

use super::{audited, check_reference, owned, require_owner};
use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::secret::unix_now;

impl Capabilities {
    pub async fn register(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
    ) -> CapabilityResult<()> {
        check_reference(kind, id)?;
        let user = self.require_user(invocation).await?;
        let mut tx = self.db.begin().await?;
        let added = sqlx::query(
            "INSERT INTO plugin_resources
             (tenant, plugin_id, kind, resource_id, owner_id, created_at)
             VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING",
        )
        .bind(&invocation.tenant)
        .bind(&invocation.plugin)
        .bind(kind)
        .bind(id)
        .bind(user)
        .bind(unix_now())
        .execute(&mut *tx)
        .await?;
        if added.rows_affected() == 0 {
            return Err(CapabilityError::Conflict(
                "the resource is already registered".into(),
            ));
        }
        let details = json!({"kind": kind, "id": id});
        audited(tx, invocation, user, "component.register", details).await
    }

    pub async fn transfer(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
        new_owner: i64,
    ) -> CapabilityResult<()> {
        check_reference(kind, id)?;
        let user = self.require_user(invocation).await?;
        let resource = owned(invocation, kind, id);
        let mut tx = self.db.begin().await?;
        require_owner(&mut tx, &invocation.tenant, &resource, user).await?;
        let moved = sqlx::query(
            "UPDATE plugin_resources SET owner_id = $5
             WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
               AND EXISTS (SELECT 1 FROM users WHERE id = $5 AND NOT is_disabled)",
        )
        .bind(&invocation.tenant)
        .bind(&resource.owner)
        .bind(kind)
        .bind(id)
        .bind(new_owner)
        .execute(&mut *tx)
        .await?;
        if moved.rows_affected() == 0 {
            return Err(CapabilityError::Invalid("unknown new owner".into()));
        }
        let details = json!({"kind": kind, "id": id, "owner": new_owner});
        audited(tx, invocation, user, "component.transfer", details).await
    }

    pub async fn unregister(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
    ) -> CapabilityResult<()> {
        check_reference(kind, id)?;
        let user = self.require_user(invocation).await?;
        let resource = owned(invocation, kind, id);
        let mut tx = self.db.begin().await?;
        require_owner(&mut tx, &invocation.tenant, &resource, user).await?;
        sqlx::query(
            "DELETE FROM plugin_resources
             WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4",
        )
        .bind(&invocation.tenant)
        .bind(&resource.owner)
        .bind(kind)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        let details = json!({"kind": kind, "id": id});
        audited(tx, invocation, user, "component.unregister", details).await
    }
}
