use serde_json::json;

use crate::secret::unix_now;

use super::super::Plugins;
use super::audit::record;
use super::check_scope;
use super::error::ComponentError;
use super::generations::lock_scope;

pub const SERVICE_IDENTITY_CAPABILITY: &str = "service-identity";

pub const KNOWN_CAPABILITIES: [&str; 10] = [
    "http",
    "files:read",
    "files:write",
    "users:read",
    "mail:send",
    "events:emit",
    "entity:links",
    "storage:kv",
    "storage:collections",
    SERVICE_IDENTITY_CAPABILITY,
];

pub fn is_known_capability(capability: &str) -> bool {
    KNOWN_CAPABILITIES.contains(&capability)
}

const DECLARES: &str = include_str!("../../../sql/plugins/component_declares_capability.sql");
const ALLOWS: &str = include_str!("../../../sql/plugins/component_capability.sql");

#[derive(Clone, Copy)]
pub struct ComponentGrant<'a> {
    pub scope: &'a str,
    pub plugin: &'a str,
    pub capability: &'a str,
    pub resource: Option<&'a str>,
}

impl ComponentGrant<'_> {
    fn stored_resource(&self) -> crate::Result<&str> {
        match self.resource {
            Some("") => Err(crate::Error::invalid("resource", "use none, not empty")),
            resource => Ok(resource.unwrap_or_default()),
        }
    }

    fn details(&self) -> serde_json::Value {
        json!({"scope": self.scope, "capability": self.capability, "resource": self.resource})
    }
}

impl Plugins {
    pub async fn grant_component_capability(
        &self,
        grant: &ComponentGrant<'_>,
        digest: &str,
        actor: Option<i64>,
    ) -> Result<(), ComponentError> {
        check_scope(grant.scope)?;
        if !is_known_capability(grant.capability) {
            return Err(ComponentError::UnsupportedCapability {
                capability: grant.capability.to_owned(),
            });
        }
        let resource = grant.stored_resource()?;
        let mut tx = self.db.begin().await?;
        lock_scope(&mut tx, grant.scope).await?;
        let is_declared: bool = sqlx::query_scalar(DECLARES)
            .bind(grant.plugin)
            .bind(digest)
            .bind(grant.capability)
            .bind(resource)
            .fetch_one(&mut *tx)
            .await?;
        if !is_declared {
            return Err(ComponentError::NotDeclared);
        }
        let added = sqlx::query(
            "INSERT INTO plugin_component_grants
             (scope, plugin_id, capability, resource, granted_by, granted_at)
             VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING",
        )
        .bind(grant.scope)
        .bind(grant.plugin)
        .bind(grant.capability)
        .bind(resource)
        .bind(actor)
        .bind(unix_now())
        .execute(&mut *tx)
        .await?
        .rows_affected()
            != 0;
        if added {
            record(
                &mut tx,
                actor,
                "component.grant",
                grant.plugin,
                grant.details(),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn revoke_component_capability(
        &self,
        grant: &ComponentGrant<'_>,
        actor: Option<i64>,
    ) -> Result<(), ComponentError> {
        let resource = grant.stored_resource()?;
        let mut tx = self.db.begin().await?;
        let removed = sqlx::query(
            "DELETE FROM plugin_component_grants
             WHERE (scope, plugin_id, capability, resource) = ($1, $2, $3, $4)",
        )
        .bind(grant.scope)
        .bind(grant.plugin)
        .bind(grant.capability)
        .bind(resource)
        .execute(&mut *tx)
        .await?
        .rows_affected()
            != 0;
        if removed {
            record(
                &mut tx,
                actor,
                "component.revoke_grant",
                grant.plugin,
                grant.details(),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn component_capability(
        &self,
        scope: &str,
        generation: i64,
        plugin: &str,
        capability: &str,
        resource: Option<&str>,
    ) -> crate::Result<bool> {
        if !is_known_capability(capability) {
            return Ok(false);
        }
        Ok(sqlx::query_scalar(ALLOWS)
            .bind(scope)
            .bind(generation)
            .bind(plugin)
            .bind(capability)
            .bind(resource.unwrap_or_default())
            .fetch_one(&self.db)
            .await?)
    }
}
