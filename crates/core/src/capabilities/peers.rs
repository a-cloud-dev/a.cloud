use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};

const INSTALLED: &str = include_str!("../../sql/plugins/peer_installed.sql");

impl Capabilities {
    pub async fn is_peer_installed(
        &self,
        invocation: &Invocation,
        peer: &str,
    ) -> CapabilityResult<bool> {
        let found: Option<(bool, bool)> = sqlx::query_as(INSTALLED)
            .bind(&invocation.scope)
            .bind(invocation.generation)
            .bind(&invocation.plugin)
            .bind(&invocation.digest)
            .bind(peer)
            .fetch_optional(&self.db)
            .await?;
        match found {
            None => Err(CapabilityError::Denied),
            Some((false, _)) => Err(CapabilityError::Invalid(
                "the plugin does not name this app under peers".into(),
            )),
            Some((true, is_installed)) => Ok(is_installed),
        }
    }
}
