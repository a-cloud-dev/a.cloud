use acloud_core::Cloud;
use acloud_core::access::{TargetKind, TrustContext, decide};
use acloud_runtime::{
    Authorizer, Caller, Denial, Digest, EntryRequest, HopRequest, Identity, PluginId, Provider,
};
use async_trait::async_trait;

const UNAVAILABLE: &str = "authorization is unavailable";
pub(crate) const PROVIDER_OFF: &str = "unavailable: the provider is switched off";

pub(super) struct CoreAuthority {
    cloud: Cloud,
}

enum Verdict {
    Allowed,
    Refused(&'static str),
}

impl CoreAuthority {
    pub(super) fn new(cloud: Cloud) -> Self {
        Self { cloud }
    }

    async fn entered(&self, entry: &EntryRequest) -> Result<(), Denial> {
        let number = entry
            .generation
            .number()
            .ok_or_else(|| Denial::new(UNAVAILABLE))?;
        let (caller, plugin) = (&entry.caller, entry.plugin.as_str());
        let live = self
            .cloud
            .plugins
            .live_component(caller.scope.as_str(), number, plugin)
            .await
            .map_err(unavailable)?;
        if live.is_none_or(|found| found.digest != entry.digest.as_str()) {
            return Err(Denial::new("the plugin is not active"));
        }
        match &caller.identity {
            Identity::User(_) => self.require_access(caller, plugin).await,
            Identity::Service(name) if name.as_ref() == plugin => Ok(()),
            Identity::Service(_) => Err(Denial::new("a service acts only for its own plugin")),
        }
    }

    async fn require_switched_on(&self, plugin: &str) -> Result<(), Denial> {
        let settings = self.cloud.instance.read().await.map_err(unavailable)?;
        if settings.disabled_apps.iter().any(|off| off == plugin) {
            return Err(Denial::new("the app is turned off"));
        }
        Ok(())
    }

    pub(super) async fn require_access(&self, caller: &Caller, plugin: &str) -> Result<(), Denial> {
        match self.verdict(caller, plugin).await.map_err(unavailable)? {
            Verdict::Allowed => Ok(()),
            Verdict::Refused(reason) => Err(Denial::new(reason)),
        }
    }

    async fn verdict(&self, caller: &Caller, plugin: &str) -> acloud_core::Result<Verdict> {
        let Some(user) = user_id(caller) else {
            return Ok(Verdict::Refused("there is no signed-in user"));
        };
        let user = self.cloud.users.find(user).await?;
        if user.is_disabled {
            return Ok(Verdict::Refused("the account is disabled"));
        }
        let snapshot = self.cloud.access.snapshot().await?;
        let Some(zone) = snapshot.zones.iter().find(|z| z.id == caller.zone.as_str()) else {
            return Ok(Verdict::Refused("the network zone is unknown"));
        };
        let trust = TrustContext {
            zone_id: zone.id.clone(),
            zone_label: zone.label.clone(),
            rank: zone.rank,
            bound_by_container: false,
        };
        let restricted = [TargetKind::App, TargetKind::Plugin]
            .into_iter()
            .any(|kind| {
                decide(&snapshot, &trust, kind, plugin)
                    .restriction()
                    .is_some()
            });
        if restricted {
            return Ok(Verdict::Refused("restricted in this network zone"));
        }
        if !user.is_admin {
            let settings = self.cloud.instance.read().await?;
            if settings.disabled_apps.iter().any(|off| off == plugin) {
                return Ok(Verdict::Refused("the app is turned off"));
            }
        }
        Ok(Verdict::Allowed)
    }

    async fn bound(&self, hop: &HopRequest) -> Result<Provider, Denial> {
        let number = hop
            .generation
            .number()
            .ok_or_else(|| Denial::new(UNAVAILABLE))?;
        let (scope, consumer) = (hop.caller.scope.as_str(), hop.consumer.as_str());
        let plugins = &self.cloud.plugins;
        let found = plugins
            .component_hop(scope, number, consumer, &hop.interface)
            .await
            .map_err(unavailable)?;
        let Some(found) = found else {
            let is_off = plugins
                .is_component_provider_off(scope, number, consumer, &hop.interface)
                .await
                .map_err(unavailable)?;
            return Err(Denial::new(if is_off {
                PROVIDER_OFF
            } else {
                "no approved binding"
            }));
        };
        match &hop.caller.identity {
            Identity::User(_) => self.require_access(&hop.caller, &found.provider).await?,
            Identity::Service(_) => self.require_switched_on(&found.provider).await?,
        }
        Ok(Provider {
            plugin: PluginId::new(found.provider),
            digest: Digest::new(found.provider_digest),
            export: found.provider_export,
        })
    }
}

#[async_trait]
impl Authorizer for CoreAuthority {
    async fn authorize_entry(&self, entry: &EntryRequest) -> Result<(), Denial> {
        self.entered(entry).await
    }

    async fn authorize(&self, hop: &HopRequest) -> Result<Provider, Denial> {
        self.bound(hop).await
    }
}

pub(super) fn user_id(caller: &Caller) -> Option<i64> {
    match &caller.identity {
        Identity::User(id) => id.parse().ok(),
        Identity::Service(_) => None,
    }
}

fn unavailable(error: acloud_core::Error) -> Denial {
    tracing::error!(%error, "component authorization failed");
    Denial::new(UNAVAILABLE)
}
