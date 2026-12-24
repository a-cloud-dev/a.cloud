use std::collections::BTreeMap;
use std::net::IpAddr;
use std::slice;
use std::sync::{Arc, Weak};
use std::time::Duration;

use acloud_core::access::{TargetKind, TrustContext, ZoneSnapshot, decide, resolve_trust};
use acloud_core::identity::{NewAuditEvent, Outcome};
use acloud_core::plugins::{AllowedOutgoing, DEFAULT_COMPONENT_SCOPE};
use acloud_core::users::User;
use acloud_core::{Cloud, Error};
use acloud_platform::{ClientConfig, Outward};
use acloud_runtime::{
    Budget, Call, Caller, Failure, Finding, Guest, Identity, LookupKind, Person, PluginId, Route,
    STEPS, Scope, ServiceHost, Target, TenantId, Val, Zone,
};
use arc_swap::ArcSwap;
use async_trait::async_trait;
use laravel::Application;
use tokio_util::sync::CancellationToken;

use crate::services::component_runtime::engine::{Engine, limits};

const RUN: &str = "run";
const INTERNAL: &str = "internal";
const STEP_TIME: Duration = Duration::from_secs(25);
const LONGEST_NAME: usize = 320;
const LONGEST_PASSWORD: usize = 128;
const LONGEST_LABEL: usize = 120;
const WITHDRAWN: &str = "this person may no longer use this connection";
const ENDING: &str = "this part is ending";

pub(super) struct PartHost {
    pub(super) engine: Weak<Engine>,
    pub(super) app: Option<Application>,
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

impl PartHost {
    fn trust(&self, zones: &ZoneSnapshot, address: IpAddr) -> TrustContext {
        resolve_trust(zones, self.fixed_zone.as_deref(), None, Some(address))
    }

    fn is_reachable_from(&self, zones: &ZoneSnapshot, address: IpAddr) -> bool {
        let trust = self.trust(zones, address);
        [TargetKind::App, TargetKind::Plugin]
            .into_iter()
            .all(|kind| {
                decide(zones, &trust, kind, &self.plugin)
                    .restriction()
                    .is_none()
            })
    }

    fn caller(&self, by: Option<&Guest>) -> Caller {
        let person = by.and_then(|guest| Some((guest.address, guest.person.as_ref()?)));
        let (zone, identity) = match person {
            Some((address, person)) => (
                self.trust(&self.zones.load(), address).zone_id,
                Identity::User(person.id.clone()),
            ),
            None => (
                INTERNAL.to_owned(),
                Identity::Service(self.plugin.as_str().into()),
            ),
        };
        Caller {
            scope: Scope::new(DEFAULT_COMPONENT_SCOPE),
            tenant: TenantId::new(DEFAULT_COMPONENT_SCOPE),
            zone: Zone::new(zone),
            identity,
            read_only: false,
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
        let plugins = &self.cloud.plugins;
        plugins
            .allowed_outgoing(DEFAULT_COMPONENT_SCOPE, &self.plugin)
            .await
    }

    fn outward(&self) -> Result<&Outward, Failure> {
        let outward = self.outward.as_deref();
        outward.ok_or_else(|| Failure::Unavailable(ENDING.to_owned()))
    }

    async fn run(
        &self,
        engine: Arc<Engine>,
        name: &str,
        input: Vec<u8>,
        by: Option<&Guest>,
    ) -> Result<Vec<u8>, String> {
        let lease = engine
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
            caller: self.caller(by),
            files: Vec::new(),
        };
        let budget = Budget {
            timeout: STEP_TIME,
            fuel: limits().max_fuel,
            value_bytes: None,
        };
        let reply = engine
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
        let event = NewAuditEvent {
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
        if let Err(error) = self.cloud.identity.audit.record(event).await {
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
        let engine = self.engine.upgrade().ok_or(ENDING)?;
        let retiring = engine.retiring.clone();
        let app = self.app.as_ref().ok_or(ENDING)?;
        let running = app.scope(async || self.run(engine, name, input, by).await);
        retiring.track_future(running).await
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
        let zones = self.zones.load_full();
        let proofs: Vec<i64> = guests
            .iter()
            .filter_map(|guest| guest.person.as_ref().map(|person| person.proof))
            .collect();
        let withdrawn = if proofs.is_empty() {
            Vec::new()
        } else {
            let tokens = &self.cloud.tokens;
            let found = tokens.withdrawn_app_tokens(&proofs).await;
            found.map_err(|error| error.to_string())?
        };
        let outgoing = if guests.iter().any(|guest| guest.target.is_some()) {
            self.outgoing().await.map_err(|error| error.to_string())?
        } else {
            AllowedOutgoing::default()
        };
        let is_unwelcome = |guest: &&Guest| {
            if let Some(target) = &guest.target {
                return zones.is_refused(guest.address)
                    || !outgoing.may_connect(&target.name, &target.host, target.port);
            }
            let person = guest.person.as_ref();
            person.is_some_and(|person| withdrawn.contains(&person.proof))
                || !self.is_reachable_from(&zones, guest.address)
        };
        Ok(guests
            .iter()
            .filter(is_unwelcome)
            .map(|guest| guest.connection)
            .collect())
    }

    async fn route(&self, target: &Target) -> Result<Route, Failure> {
        let allowed = self.outgoing_now().await?;
        if !allowed.may_connect(&target.name, &target.host, target.port) {
            return Err(Failure::Denied);
        }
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

    async fn look_up(&self, kind: LookupKind, name: &str) -> Result<Option<Finding>, Failure> {
        if !self.outgoing_now().await?.may_look_up() {
            return Err(Failure::Denied);
        }
        let zones = self.zones.load_full();
        self.outward()?.look_up(kind, name, &zones).await
    }
}
