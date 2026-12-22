use crate::access::{TargetKind, TrustContext, decide};

use super::super::components::ComponentHop;
use super::snapshot::{Generation, Snapshot};

#[derive(Clone, Copy, Debug)]
pub enum Who<'a> {
    Person(Option<i64>),
    Service(&'a str),
}

impl Who<'_> {
    pub(super) fn person(self) -> Option<i64> {
        match self {
            Self::Person(user) => user,
            Self::Service(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Actor<'a> {
    pub scope: &'a str,
    pub generation: i64,
    pub who: Who<'a>,
    pub zone: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict<T> {
    Allowed(T),
    Refused(&'static str),
}

pub(super) const NOT_ACTIVE: &str = "the plugin is not active";
pub(super) const NO_BINDING: &str = "no approved binding";
pub const PROVIDER_OFF: &str = "unavailable: the provider is switched off";
pub(super) const NO_ACCOUNT: &str = "the account does not exist";

#[derive(Clone, Copy)]
pub(super) enum Question<'a> {
    Enter {
        plugin: &'a str,
        digest: &'a str,
    },
    Hop {
        consumer: &'a str,
        interface: &'a str,
    },
}

pub(super) enum Answer {
    Unknown,
    Decided(Verdict<Option<ComponentHop>>),
}

impl Snapshot {
    pub(super) fn answer(&self, actor: &Actor<'_>, question: Question<'_>) -> Answer {
        let Some(generation) = self
            .scopes
            .get(actor.scope)
            .and_then(|found| found.get(&actor.generation))
        else {
            return Answer::Unknown;
        };
        let (target, hop) = match bound(generation, question) {
            Ok(found) => found,
            Err(reason) => return Answer::Decided(Verdict::Refused(reason)),
        };
        if let Who::Service(name) = actor.who {
            return Answer::Decided(match self.service_refusal(name, question, target) {
                Some(reason) => Verdict::Refused(reason),
                None => Verdict::Allowed(hop),
            });
        }
        let Some(user) = actor.who.person() else {
            return Answer::Decided(Verdict::Refused("there is no signed-in user"));
        };
        let Some(account) = self.accounts.get(&user) else {
            return Answer::Unknown;
        };
        if account.is_disabled {
            return Answer::Decided(Verdict::Refused("the account is disabled"));
        }
        Answer::Decided(
            match self.restriction(actor.zone, account.is_admin, target) {
                Some(reason) => Verdict::Refused(reason),
                None => Verdict::Allowed(hop),
            },
        )
    }

    fn service_refusal(
        &self,
        name: &str,
        question: Question<'_>,
        target: &str,
    ) -> Option<&'static str> {
        match question {
            Question::Enter { plugin, .. } => {
                (plugin != name).then_some("a service acts only for its own plugin")
            }
            Question::Hop { .. } => self.is_off(target).then_some("the app is turned off"),
        }
    }

    fn is_off(&self, plugin: &str) -> bool {
        self.disabled_apps.iter().any(|app| app == plugin)
    }

    fn restriction(&self, zone: &str, is_admin: bool, plugin: &str) -> Option<&'static str> {
        let Some(zone) = self.zones.zones.iter().find(|found| found.id == zone) else {
            return Some("the network zone is unknown");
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
                decide(&self.zones, &trust, kind, plugin)
                    .restriction()
                    .is_some()
            });
        if restricted {
            return Some("restricted in this network zone");
        }
        let off = !is_admin && self.is_off(plugin);
        off.then_some("the app is turned off")
    }
}

fn bound<'a>(
    generation: &'a Generation,
    question: Question<'a>,
) -> Result<(&'a str, Option<ComponentHop>), &'static str> {
    match question {
        Question::Enter { plugin, digest } => generation
            .members
            .get(plugin)
            .filter(|active| *active == digest)
            .map(|_| (plugin, None))
            .ok_or(NOT_ACTIVE),
        Question::Hop {
            consumer,
            interface,
        } => generation
            .edges
            .get(consumer)
            .and_then(|bound| bound.get(interface))
            .map(|hop| (hop.provider.as_str(), Some(hop.clone())))
            .ok_or(NO_BINDING),
    }
}
