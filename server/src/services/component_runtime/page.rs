use acloud_core::plugins::ComponentPageRef;
use acloud_runtime::{Caller, Denial};
use tokio_util::sync::CancellationToken;

use super::engine::Engine;
use super::failure::RuntimeFailure;
use super::flight::Flight;
use super::generations::Lease;
use super::page_wire::PageVisit;
use crate::support::plugin_page::PageAnswer;

impl Engine {
    async fn open_page(
        &self,
        lease: &Lease,
        plugin: &str,
        caller: &Caller,
    ) -> Result<(String, ComponentPageRef), RuntimeFailure> {
        let plugins = &self.cloud.plugins;
        let live = plugins
            .live_component(caller.scope.as_str(), lease.serving.number, plugin)
            .await?
            .ok_or(RuntimeFailure::NoEndpoint)?;
        self.authority
            .require_access(caller, plugin)
            .await
            .map_err(denied)?;
        let page = plugins
            .component_page(plugin, &live.digest)
            .await?
            .ok_or(RuntimeFailure::NoEndpoint)?;
        Ok((live.digest, page))
    }
}

fn denied(denial: Denial) -> RuntimeFailure {
    RuntimeFailure::Call(acloud_runtime::Error::Denied(denial.to_string()))
}

impl Flight {
    pub(crate) async fn open_page(
        &self,
        plugin: &str,
        caller: &Caller,
    ) -> Result<ComponentPageRef, RuntimeFailure> {
        let lease = self.lease().await?;
        let (_, page) = self.engine().open_page(&lease, plugin, caller).await?;
        Ok(page)
    }

    pub(crate) async fn page_bundle(
        &self,
        plugin: &str,
        caller: &Caller,
        bundle_digest: &str,
    ) -> Result<Vec<u8>, RuntimeFailure> {
        let lease = self.lease().await?;
        let engine = self.engine();
        let (digest, _) = engine.open_page(&lease, plugin, caller).await?;
        engine
            .cloud
            .plugins
            .component_bundle(plugin, &digest, bundle_digest)
            .await?
            .ok_or(RuntimeFailure::NoEndpoint)
    }

    pub(crate) async fn handle_page(
        &self,
        plugin: &str,
        caller: Caller,
        visit: PageVisit,
    ) -> Result<PageAnswer, RuntimeFailure> {
        let lease = self.lease().await?;
        let cancel = CancellationToken::new();
        self.engine()
            .handle_page(&lease, plugin, caller, visit, cancel)
            .await
    }
}
