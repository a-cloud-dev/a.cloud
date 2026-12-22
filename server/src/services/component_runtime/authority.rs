use acloud_core::Cloud;
use acloud_core::plugins::{Actor, Rights, Verdict};
use acloud_runtime::{
    Authorizer, Caller, Denial, Digest, EntryRequest, HopRequest, Identity, PluginId, Provider,
};
use async_trait::async_trait;

const UNAVAILABLE: &str = "authorization is unavailable";

pub(super) struct CoreAuthority {
    rights: Rights,
}

impl CoreAuthority {
    pub(super) fn new(cloud: Cloud) -> Self {
        Self {
            rights: cloud.plugins.rights(),
        }
    }
}

#[async_trait]
impl Authorizer for CoreAuthority {
    async fn authorize_entry(&self, entry: &EntryRequest) -> Result<(), Denial> {
        let actor = actor(&entry.caller, entry.generation.as_str())?;
        let verdict = self
            .rights
            .enter(&actor, entry.plugin.as_str(), entry.digest.as_str())
            .await
            .map_err(unavailable)?;
        allowed(verdict)
    }

    async fn authorize(&self, hop: &HopRequest) -> Result<Provider, Denial> {
        let actor = actor(&hop.caller, hop.generation.as_str())?;
        let verdict = self
            .rights
            .hop(&actor, hop.consumer.as_str(), &hop.interface)
            .await
            .map_err(unavailable)?;
        allowed(verdict).map(|found| Provider {
            plugin: PluginId::new(found.provider),
            digest: Digest::new(found.provider_digest),
            export: found.provider_export,
        })
    }
}

fn actor<'a>(caller: &'a Caller, generation: &str) -> Result<Actor<'a>, Denial> {
    Ok(Actor {
        scope: caller.scope.as_str(),
        generation: generation_number(generation).ok_or_else(|| Denial::new(UNAVAILABLE))?,
        user: user_id(caller),
        zone: caller.zone.as_str(),
    })
}

fn allowed<T>(verdict: Verdict<T>) -> Result<T, Denial> {
    match verdict {
        Verdict::Allowed(found) => Ok(found),
        Verdict::Refused(reason) => Err(Denial::new(reason)),
    }
}

pub(super) fn user_id(caller: &Caller) -> Option<i64> {
    match &caller.identity {
        Identity::User(id) => id.parse().ok(),
        Identity::Service(_) => None,
    }
}

fn generation_number(id: &str) -> Option<i64> {
    id.split_once(':')?.0.parse().ok()
}

fn unavailable(error: acloud_core::Error) -> Denial {
    tracing::error!(%error, "component authorization failed");
    Denial::new(UNAVAILABLE)
}
