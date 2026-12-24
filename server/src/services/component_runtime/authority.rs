use acloud_core::Cloud;
use acloud_core::plugins::{Actor, PROVIDER_OFF, Rights, Verdict, Who};
use acloud_runtime::{
    Authorizer, Caller, Denial, Digest, EntryRequest, GenerationId, HopRequest, Identity, PluginId,
    Provider,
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

    pub(super) fn revision(&self) -> Option<i64> {
        self.rights.leased_revision()
    }
}

#[async_trait]
impl Authorizer for CoreAuthority {
    async fn authorize_entry(&self, entry: &EntryRequest) -> Result<(), Denial> {
        let actor = actor(&entry.caller, &entry.generation)?;
        let verdict = self
            .rights
            .enter(&actor, entry.plugin.as_str(), entry.digest.as_str())
            .await
            .map_err(unavailable)?;
        allowed(verdict)
    }

    async fn authorize(&self, hop: &HopRequest) -> Result<Provider, Denial> {
        let actor = actor(&hop.caller, &hop.generation)?;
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

fn actor<'a>(caller: &'a Caller, generation: &GenerationId) -> Result<Actor<'a>, Denial> {
    let who = match &caller.identity {
        Identity::Service(name) => Who::Service(name),
        Identity::User(_) => Who::Person(user_id(caller)),
    };
    Ok(Actor {
        scope: caller.scope.as_str(),
        generation: generation
            .number()
            .ok_or_else(|| Denial::unavailable(UNAVAILABLE))?,
        who,
        zone: caller.zone.as_str(),
    })
}

fn allowed<T>(verdict: Verdict<T>) -> Result<T, Denial> {
    match verdict {
        Verdict::Allowed(found) => Ok(found),
        Verdict::Unavailable(PROVIDER_OFF) => Err(Denial::provider_gone(PROVIDER_OFF)),
        Verdict::Refused(reason) => Err(Denial::new(reason)),
        Verdict::Unavailable(reason) => Err(Denial::unavailable(reason)),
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
    Denial::unavailable(UNAVAILABLE)
}
