use acloud_base::audit::note;
use std::collections::BTreeMap;
use std::net::IpAddr;
use std::slice;
use std::sync::{Arc, Weak};
use std::time::Duration;

use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_base::Error;
use acloud_base::audit::{Event, Outcome};
use acloud_core::Cloud;
use acloud_core::users::User;
use acloud_platform::{ClientConfig, Outward};
use acloud_rights::zones::ZoneSnapshot;
use acloud_rights::{AllowedOutgoing, Error as CapabilityError};
use acloud_runtime::{
    Budget, Call, Caller, Failure, Finding, Guest, Identity, KeptKey, Limits, LookupKind, Person,
    PluginId, Route, STEPS, Scope, ServiceHost, Target, TenantId, Val, Zone,
};
use arc_swap::ArcSwap;
use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use super::welcome::{Networks, Welcome};
use crate::running::Core;
use crate::surroundings::{Surroundings, inside};

const RUN: &str = "run";
const INTERNAL: &str = "internal";
const STEP_TIME: Duration = Duration::from_secs(25);
const LONGEST_NAME: usize = 320;
const LONGEST_PASSWORD: usize = 128;
const LONGEST_LABEL: usize = 120;
const WITHDRAWN: &str = "this person may no longer use this connection";
const UNREADABLE: &str = "the key cannot be read right now";
const ENDING: &str = "this part is ending";

pub(super) struct PartHost {
    pub(super) core: Weak<Core>,
    pub(super) around: Option<Arc<dyn Surroundings>>,
    pub(super) outward: Option<Arc<Outward>>,
    pub(super) cloud: Cloud,
    pub(super) zones: Arc<ArcSwap<ZoneSnapshot>>,
    pub(super) fixed_zone: Option<String>,
    pub(super) plugin: String,
    pub(super) digest: String,
}

fn is_malformed(name: &str, password: &str) -> bool {
    name.is_empty()
        || password.is_empty()
        || name.len() > LONGEST_NAME
        || password.len() > LONGEST_PASSWORD
        || name.chars().any(char::is_control)
}

fn unknown(error: Error) -> Failure {
    tracing::error!(%error, "the rights of an app to connect cannot be read");
    Failure::Unavailable("the server cannot check this right now".to_owned())
}

fn bytes(value: &Val) -> Option<Vec<u8>> {
    let Val::List(items) = value else {
        return None;
    };
    items
        .iter()
        .map(|item| match item {
            Val::U8(byte) => Some(*byte),
            _ => None,
        })
        .collect()
}

fn answer(results: &[Val]) -> Result<Vec<u8>, String> {
    let found = match results {
        [Val::Result(Ok(Some(value)))] => bytes(value),
        [Val::Result(Err(Some(reason)))] => match reason.as_ref() {
            Val::String(reason) => return Err(reason.clone()),
            _ => None,
        },
        _ => None,
    };
    found.ok_or_else(|| "the step returned something else".to_owned())
}

fn caller(networks: &Networks, plugin: &str, by: Option<&Guest>) -> Caller {
    let zone = by.map_or_else(
        || INTERNAL.to_owned(),
        |guest| networks.trust(guest.address).zone_id,
    );
    let person = by.and_then(|guest| guest.person.as_ref());
    let identity = person.map_or_else(
        || Identity::Service(plugin.into()),
        |person| Identity::User(person.id.clone()),
    );
    Caller {
        is_guest: by.is_some() && person.is_none(),
        address: by.map(|guest| guest.address),
        by_hand: None,
        scope: Scope::new(DEFAULT_COMPONENT_SCOPE),
        tenant: TenantId::new(DEFAULT_COMPONENT_SCOPE),
        zone: Zone::new(zone),
        identity,
        read_only: false,
        agent_key: None,
        is_unattended: by.is_none(),
    }
}

impl PartHost {
    fn networks(&self) -> Networks {
        Networks {
            zones: self.zones.load_full(),
            fixed_zone: self.fixed_zone.clone(),
        }
    }

    async fn outgoing_now(&self) -> Result<AllowedOutgoing, Failure> {
        let allowed = self.outgoing().await.map_err(unknown)?;
        if allowed.is_for(&self.digest) {
            Ok(allowed)
        } else {
            Err(Failure::Unavailable(ENDING.to_owned()))
        }
    }

    async fn outgoing(&self) -> Result<AllowedOutgoing, Error> {
        let mut found = acloud_rights::outgoing(
            &mut *self.cloud.connection().await?,
            DEFAULT_COMPONENT_SCOPE,
            &[&self.plugin],
        )
        .await?;
        Ok(found.remove(&self.plugin).unwrap_or_default())
    }

    async fn allowed(&self, target: &Target) -> Result<(), Failure> {
        let allowed = self.outgoing_now().await?;
        if allowed.may_connect(&target.name, &target.host, target.port) {
            Ok(())
        } else {
            Err(Failure::Denied)
        }
    }

    fn outward(&self) -> Result<&Outward, Failure> {
        let outward = self.outward.as_deref();
        outward.ok_or_else(|| Failure::Unavailable(ENDING.to_owned()))
    }

    async fn run(
        &self,
        core: Arc<Core>,
        name: &str,
        input: Vec<u8>,
        by: Option<&Guest>,
    ) -> Result<Vec<u8>, String> {
        let lease = core
            .current_lease()
            .await
            .map_err(|error| error.to_string())?;
        if lease.serving.digests.get(&self.plugin) != Some(&self.digest) {
            return Err(ENDING.to_owned());
        }
        let call = Call {
            generation: lease.serving.id.clone(),
            plugin: PluginId::new(self.plugin.as_str()),
            interface: STEPS.to_owned(),
            function: RUN.to_owned(),
            args: vec![
                Val::String(name.to_owned()),
                Val::List(input.into_iter().map(Val::U8).collect()),
            ],
            caller: caller(&self.networks(), &self.plugin, by),
            files: Vec::new(),
        };
        let budget = Budget {
            timeout: STEP_TIME,
            fuel: Limits::default().max_fuel,
            value_bytes: None,
        };
        let reply = core
            .runtime
            .invoke(call, budget, CancellationToken::new())
            .await
            .map_err(|error| error.to_string())?;
        answer(&reply.results)
    }

    async fn record(&self, name: &str, address: IpAddr, found: &Result<(User, i64), Error>) {
        let mut details = BTreeMap::from([("plugin".to_owned(), self.plugin.clone())]);
        if let Err(error) = found {
            details.insert("reason".to_owned(), error.to_string());
        }
        let event = Event {
            actor_id: found.as_ref().ok().map(|(user, _)| user.id),
            actor_name: name
                .chars()
                .filter(|letter| !letter.is_control())
                .take(LONGEST_LABEL)
                .collect(),
            action: "plugin.connection.login".to_owned(),
            outcome: if found.is_ok() {
                Outcome::Ok
            } else {
                Outcome::Fail
            },
            object_type: "plugin".to_owned(),
            object_id: self.plugin.clone(),
            object_label: self.plugin.clone(),
            ip: address.to_string(),
            user_agent: String::new(),
            details,
        };
        if let Err(error) = note(&self.cloud.base, event).await {
            tracing::warn!(%error, "the audit row of a login on a connection was not written");
        }
    }
}

#[async_trait]
impl ServiceHost for PartHost {
    async fn step(
        &self,
        name: &str,
        input: Vec<u8>,
        by: Option<&Guest>,
    ) -> Result<Vec<u8>, String> {
        if let Some(guest) = by
            && !self.unwelcome(slice::from_ref(guest)).await?.is_empty()
        {
            return Err(WITHDRAWN.to_owned());
        }
        let core = self.core.upgrade().ok_or(ENDING)?;
        let retiring = core.retiring.clone();
        let around = self.around.as_ref().ok_or(ENDING)?;
        let running = inside(&**around, self.run(core, name, input, by));
        retiring.track_future(running).await.ok_or(ENDING)?
    }

    fn turned_away(&self, step: &str, guest: &Guest) {
        if let Some(core) = self.core.upgrade() {
            core.audit.turned_away(guest.address, &self.plugin, step);
        }
    }

    async fn sign_in(&self, name: &str, password: &str, address: IpAddr) -> Option<Person> {
        if is_malformed(name, password) {
            return None;
        }
        let client = address.to_string();
        let tokens = &self.cloud.tokens;
        let found = tokens
            .authenticate_for_app(&self.plugin, name, password, &client)
            .await;
        if !matches!(found, Err(Error::Throttled)) {
            self.record(name, address, &found).await;
        }
        found.ok().map(|(user, proof)| Person {
            id: user.id.to_string().into(),
            proof,
        })
    }

    async fn unwelcome(&self, guests: &[Guest]) -> Result<Vec<u64>, String> {
        let known: Vec<_> = guests
            .iter()
            .map(|guest| (self.plugin.as_str(), guest))
            .collect();
        let welcome = Welcome::ask(&self.cloud, self.networks(), &known)
            .await
            .map_err(|error| error.to_string())?;
        Ok(guests
            .iter()
            .filter(|guest| welcome.refuses(&self.plugin, guest))
            .map(|guest| guest.connection)
            .collect())
    }

    async fn route(&self, target: &Target) -> Result<Route, Failure> {
        self.allowed(target).await?;
        let Target { name, host, port } = target;
        let zones = self.zones.load_full();
        let route = self.outward()?.route(host, *port, &zones).await?;
        let addresses = &route.addresses;
        tracing::info!(plugin = %self.plugin, %name, %host, port, ?addresses, "an app connects");
        Ok(route)
    }

    fn trusted(&self) -> Result<Arc<ClientConfig>, String> {
        self.outward.as_ref().ok_or(ENDING)?.trusted()
    }

    async fn kept_key(&self, target: &Target, name: &str) -> Result<KeptKey, Failure> {
        self.allowed(target).await?;
        let ending = || Failure::Unavailable(ENDING.to_owned());
        let core = self.core.upgrade().ok_or_else(ending)?;
        let around = self.around.as_ref().ok_or_else(ending)?;
        let Target {
            name: way,
            host,
            port,
        } = target;
        let secrets = &core.services.capabilities.secrets;
        let reading = secrets.for_connection(
            DEFAULT_COMPONENT_SCOPE,
            (DEFAULT_COMPONENT_SCOPE, &self.plugin, name),
            (way, host, *port),
        );
        match inside(&**around, reading).await.ok_or_else(ending)? {
            Ok(Some(kept)) => {
                let person = kept.owner;
                tracing::info!(plugin = %self.plugin, key = %name, person, %way, %host, port, "an app signs in with a kept key");
                Ok(KeptKey::new(kept.secret.reveal().to_owned()))
            }
            Ok(None) => Err(Failure::Missing),
            Err(CapabilityError::Invalid(_)) => Err(Failure::Invalid),
            Err(CapabilityError::Denied) => Err(Failure::Denied),
            Err(error) => {
                tracing::error!(plugin = %self.plugin, %error, "cannot read a kept key");
                Err(Failure::Unavailable(UNREADABLE.to_owned()))
            }
        }
    }

    async fn look_up(&self, kind: LookupKind, name: &str) -> Result<Option<Finding>, Failure> {
        if !self.outgoing_now().await?.may_look_up() {
            return Err(Failure::Denied);
        }
        let zones = self.zones.load_full();
        self.outward()?.look_up(kind, name, &zones).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guest(person: Option<Person>) -> Guest {
        Guest {
            connection: 1,
            address: "192.0.2.7".parse().expect("an address"),
            person,
            target: None,
        }
    }

    #[test]
    fn a_step_for_a_connection_runs_in_the_zone_it_came_from() {
        let networks = Networks {
            zones: Arc::default(),
            fixed_zone: None,
        };
        let stranger = caller(&networks, "mail", Some(&guest(None)));
        let known = caller(
            &networks,
            "mail",
            Some(&guest(Some(Person {
                id: "7".into(),
                proof: 1,
            }))),
        );
        let itself = caller(&networks, "mail", None);

        assert_eq!(stranger.zone, Zone::new("public"));
        assert_eq!(stranger.identity, Identity::Service("mail".into()));
        assert_eq!(known.zone, Zone::new("public"));
        assert_eq!(known.identity, Identity::User("7".into()));
        assert_eq!(itself.zone, Zone::new(INTERNAL));
        assert!(stranger.is_guest && !known.is_guest && !itself.is_guest);
        assert_eq!(stranger.address, Some(guest(None).address));
        assert_eq!(known.address, stranger.address);
        assert_eq!(itself.address, None);
        assert!(!stranger.is_unattended && !known.is_unattended);
        assert!(itself.is_unattended);
    }
}
