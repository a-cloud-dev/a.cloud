use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};

const ALLOWS: &str = include_str!("../../sql/plugins/platform_grant.sql");

impl Capabilities {
    pub async fn require_grant(
        &self,
        invocation: &Invocation,
        interface: &str,
    ) -> CapabilityResult<()> {
        let capability = interface.split('@').next().unwrap_or(interface);
        let allowed: bool = sqlx::query_scalar(ALLOWS)
            .bind(&invocation.scope)
            .bind(invocation.generation)
            .bind(&invocation.plugin)
            .bind(&invocation.digest)
            .bind(capability)
            .fetch_one(&self.db)
            .await?;
        if allowed {
            Ok(())
        } else {
            Err(CapabilityError::Denied)
        }
    }
}
