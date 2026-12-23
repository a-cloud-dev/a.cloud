use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};

const APPROVED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_live_members m
    JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND g.capability = 'http' AND g.resource = $5
      AND coalesce(m.manifest_json -> 'capabilities' -> 'http' ? $5, false))";

impl Capabilities {
    pub async fn require_host(&self, invocation: &Invocation, host: &str) -> CapabilityResult<()> {
        let is_approved: bool = sqlx::query_scalar(APPROVED)
            .bind(&invocation.scope)
            .bind(invocation.generation)
            .bind(&invocation.plugin)
            .bind(&invocation.digest)
            .bind(host)
            .fetch_one(&self.db)
            .await?;
        if is_approved {
            Ok(())
        } else {
            Err(CapabilityError::Denied)
        }
    }
}
