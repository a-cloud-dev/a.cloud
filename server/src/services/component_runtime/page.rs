use acloud_api::InstalledApp;
use acloud_core::plugins::ComponentPageRef;
use acloud_runtime::{Authorizer, Caller, Denial, Digest, EntryRequest, PluginId};
use tokio_util::sync::CancellationToken;

use super::engine::{Engine, HANDLER_FUNCTION, PAGE_INTERFACE};
use super::failure::RuntimeFailure;
use super::flight::Flight;
use super::generations::Lease;
use super::page_wire::PageVisit;
use crate::support::plugin_page::{PageAnswer, logo_address};

impl Engine {
    async fn open_page(
        &self,
        lease: &Lease,
        plugin: &str,
        caller: &Caller,
    ) -> Result<(String, ComponentPageRef), RuntimeFailure> {
        let plugins = &self.cloud.plugins;
        let digest = plugins
            .live_component_digest(caller.scope.as_str(), lease.serving.number, plugin)
            .await?
            .ok_or(RuntimeFailure::NoEndpoint)?;
        let entry = EntryRequest {
            caller: caller.clone(),
            generation: lease.serving.id.clone(),
            plugin: PluginId::new(plugin),
            digest: Digest::new(digest.clone()),
            interface: PAGE_INTERFACE.to_owned(),
            function: HANDLER_FUNCTION.to_owned(),
        };
        self.authority
            .authorize_entry(&entry)
            .await
            .map_err(denied)?;
        let page = plugins
            .component_page(plugin, &digest)
            .await?
            .ok_or(RuntimeFailure::NoEndpoint)?;
        Ok((digest, page))
    }
}

fn page_name(page: &ComponentPageRef) -> String {
    let name = page.manifest.get("name").and_then(|name| name.as_str());
    name.unwrap_or_default().to_owned()
}

fn denied(denial: Denial) -> RuntimeFailure {
    RuntimeFailure::Call(acloud_runtime::Error::Denied(denial.to_string()))
}

impl Flight {
    pub(crate) async fn logo_of(&self, plugin: &str) -> Result<Option<String>, RuntimeFailure> {
        let found = self.engine().cloud.plugins.logo(plugin).await?;
        Ok(found.map(|file| logo_address(plugin, &file.sha256)))
    }

    pub(crate) async fn installed_apps(
        &self,
        caller: &Caller,
    ) -> Result<Vec<InstalledApp>, RuntimeFailure> {
        let lease = self.lease().await?;
        let mut plugins: Vec<&String> = lease.serving.page_plugins.iter().collect();
        plugins.sort();
        let mut apps = Vec::new();
        for plugin in plugins {
            match self.engine().open_page(&lease, plugin, caller).await {
                Ok((_, page)) => apps.push(InstalledApp {
                    id: plugin.clone(),
                    name: page_name(&page),
                    logo: self.logo_of(plugin).await?,
                }),
                Err(RuntimeFailure::Call(acloud_runtime::Error::Denied(_))) => {}
                Err(failure) => return Err(failure),
            }
        }
        Ok(apps)
    }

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
