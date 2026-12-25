use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};

const ALLOWS: &str = include_str!("../../sql/plugins/platform_grant.sql");
const SERVES: &str = include_str!("../../sql/plugins/platform_member.sql");

pub const FREE_INTERFACES: [&str; 4] = [
    "acloud:platform/log",
    "acloud:platform/types",
    "acloud:platform/transactions",
    "acloud:platform/peers",
];

impl Capabilities {
    pub async fn require_grant(
        &self,
        invocation: &Invocation,
        interface: &str,
    ) -> CapabilityResult<()> {
        let capability = interface.split('@').next().unwrap_or(interface);
        let is_free = FREE_INTERFACES.contains(&capability);
        let statement = if is_free { SERVES } else { ALLOWS };
        let mut query = sqlx::query_scalar(statement)
            .bind(&invocation.scope)
            .bind(invocation.generation)
            .bind(&invocation.plugin)
            .bind(&invocation.digest);
        if !is_free {
            query = query.bind(capability);
        }
        let allowed: bool = query.fetch_one(&self.db).await?;
        if allowed {
            Ok(())
        } else {
            Err(CapabilityError::Denied)
        }
    }
}
