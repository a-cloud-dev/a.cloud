use acloud_core::capabilities::{Invocation, LiveSubject, Principal, RoomRights, Watcher};
use acloud_core::plugins::{ComponentPageRef, LivePage};
use acloud_runtime::{
    Authorizer, Caller, Denial, Digest, EntryRequest, GenerationId, HopRequest, Identity, PluginId,
};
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

fn entry(caller: &Caller, page: &LivePage) -> EntryRequest {
    EntryRequest {
        caller: caller.clone(),
        generation: GenerationId::numbered(page.generation, 0),
        plugin: PluginId::new(page.plugin.as_str()),
        digest: Digest::new(page.digest.clone()),
        interface: PAGE_INTERFACE.to_owned(),
        function: HANDLER_FUNCTION.to_owned(),
    }
}

fn denied(denial: Denial) -> RuntimeFailure {
    RuntimeFailure::Call(acloud_runtime::Error::Denied(denial.to_string()))
}

impl Flight {
    pub(crate) async fn logo_of(&self, plugin: &str) -> Result<Option<String>, RuntimeFailure> {
        let found = self.engine().cloud.plugins.logo(plugin).await?;
        Ok(found.map(|file| logo_address(plugin, &file.sha256)))
    }

    pub(crate) async fn may_open(&self, caller: &Caller, page: &LivePage) -> bool {
        let entry = entry(caller, page);
        self.engine()
            .authority
            .authorize_entry(&entry)
            .await
            .is_ok()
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

    pub(crate) async fn person_using(
        &self,
        plugin: &str,
        caller: &Caller,
        interface: &str,
    ) -> Result<Invocation, RuntimeFailure> {
        let lease = self.lease().await?;
        let engine = self.engine();
        let (digest, _) = engine.open_page(&lease, plugin, caller).await?;
        let Identity::User(user) = &caller.identity else {
            return Err(denied(Denial::new("nobody is signed in")));
        };
        let hop = HopRequest {
            caller: caller.clone(),
            generation: lease.serving.id.clone(),
            consumer: PluginId::new(plugin),
            consumer_digest: Digest::new(digest.clone()),
            interface: interface.to_owned(),
            function: String::new(),
            chain: Vec::new(),
        };
        engine.authority.authorize(&hop).await.map_err(denied)?;
        Ok(Invocation {
            scope: caller.scope.as_str().to_owned(),
            generation: lease.serving.number,
            tenant: caller.tenant.as_str().to_owned(),
            plugin: plugin.to_owned(),
            digest,
            principal: Principal::User(user.parse().unwrap_or_default()),
        })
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

    pub(crate) async fn may_watch(
        &self,
        plugin: &str,
        caller: &Caller,
        subjects: &[&LiveSubject],
    ) -> Result<Vec<bool>, RuntimeFailure> {
        let lease = self.lease().await?;
        let engine = self.engine();
        let (digest, _) = engine.open_page(&lease, plugin, caller).await?;
        let Identity::User(user) = &caller.identity else {
            return Ok(vec![false; subjects.len()]);
        };
        let watcher = Watcher {
            tenant: caller.tenant.as_str(),
            plugin,
            digest: &digest,
            user: user.parse().unwrap_or_default(),
        };
        let mut allowed = Vec::with_capacity(subjects.len());
        for subject in subjects {
            let may = engine
                .services
                .capabilities
                .may_watch(watcher, subject)
                .await;
            allowed.push(may.map_err(|_| RuntimeFailure::Stopped)?);
        }
        Ok(allowed)
    }

    pub(crate) async fn room_access(
        &self,
        plugin: &str,
        caller: &Caller,
        (kind, id): (&str, &str),
    ) -> Result<(String, RoomRights), RuntimeFailure> {
        let lease = self.lease().await?;
        let engine = self.engine();
        let (digest, page) = engine.open_page(&lease, plugin, caller).await?;
        let assets = page.assets_digest.unwrap_or_default();
        let version = format!("{}.{assets}", page.bundle_digest);
        let Identity::User(user) = &caller.identity else {
            return Ok((version, RoomRights::default()));
        };
        let watcher = Watcher {
            tenant: caller.tenant.as_str(),
            plugin,
            digest: &digest,
            user: user.parse().unwrap_or_default(),
        };
        let rights = engine
            .services
            .capabilities
            .room_rights(watcher, kind, id)
            .await
            .map_err(|_| RuntimeFailure::Stopped)?;
        Ok((version, rights))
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
