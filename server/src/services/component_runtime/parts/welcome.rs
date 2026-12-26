use std::collections::{BTreeSet, HashMap, HashSet};
use std::net::IpAddr;
use std::sync::Arc;

use acloud_base::Error;
use acloud_core::Cloud;
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use acloud_rights::AllowedOutgoing;
use acloud_rights::zones::{TargetKind, TrustContext, ZoneSnapshot, decide, resolve_trust};
use acloud_runtime::Guest;

pub(super) struct Networks {
    pub(super) zones: Arc<ZoneSnapshot>,
    pub(super) fixed_zone: Option<String>,
}

impl Networks {
    pub(super) fn trust(&self, address: IpAddr) -> TrustContext {
        resolve_trust(&self.zones, self.fixed_zone.as_deref(), None, Some(address))
    }

    fn let_in(&self, plugin: &str, address: IpAddr) -> bool {
        let trust = self.trust(address);
        [TargetKind::App, TargetKind::Plugin]
            .into_iter()
            .all(|kind| {
                decide(&self.zones, &trust, kind, plugin)
                    .restriction()
                    .is_none()
            })
    }
}

pub(super) struct Welcome {
    networks: Networks,
    withdrawn: HashSet<i64>,
    outgoing: HashMap<String, AllowedOutgoing>,
}

impl Welcome {
    pub(super) async fn ask(
        cloud: &Cloud,
        networks: Networks,
        guests: &[(&str, &Guest)],
    ) -> Result<Self, Error> {
        let mut proofs = Vec::new();
        let mut reaching = BTreeSet::new();
        for (plugin, guest) in guests {
            proofs.extend(guest.person.as_ref().map(|person| person.proof));
            reaching.extend(guest.target.as_ref().map(|_| *plugin));
        }
        let withdrawn = if proofs.is_empty() {
            Vec::new()
        } else {
            cloud.tokens.withdrawn_app_tokens(&proofs).await?
        };
        let outgoing = if reaching.is_empty() {
            HashMap::new()
        } else {
            let reaching: Vec<&str> = reaching.into_iter().collect();
            acloud_rights::outgoing(
                &mut *cloud.connection().await?,
                DEFAULT_COMPONENT_SCOPE,
                &reaching,
            )
            .await?
        };
        Ok(Self {
            networks,
            withdrawn: withdrawn.into_iter().collect(),
            outgoing,
        })
    }

    pub(super) fn refuses(&self, plugin: &str, guest: &Guest) -> bool {
        if let Some(target) = &guest.target {
            let may_connect = self.outgoing.get(plugin).is_some_and(|outgoing| {
                outgoing.may_connect(&target.name, &target.host, target.port)
            });
            return !may_connect || self.networks.zones.is_refused(guest.address);
        }
        let is_withdrawn = |proof: i64| self.withdrawn.contains(&proof);
        guest
            .person
            .as_ref()
            .is_some_and(|person| is_withdrawn(person.proof))
            || !self.networks.let_in(plugin, guest.address)
    }
}
