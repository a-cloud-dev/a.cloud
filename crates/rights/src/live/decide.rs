use crate::zones::{TargetKind, TrustContext, decide};

use super::hop::Hop;
use super::snapshot::{Accounts, Generation, Member, Snapshot};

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
    Unavailable(&'static str),
}

pub(super) const NOT_ACTIVE: &str = "the plugin is not active";
const NOT_GIVEN: &str = "the right was not given";
pub(super) const NO_BINDING: &str = "no approved binding";
pub const PROVIDER_OFF: &str = "unavailable: the provider is switched off";
pub(super) const NO_ACCOUNT: &str = "the account does not exist";
const DISABLED: &str = "the account is disabled";

#[derive(Clone, Copy)]
pub(super) struct Given<'a> {
    pub(super) capability: &'a str,
    pub(super) resource: &'a str,
}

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
    Use {
        plugin: &'a str,
        digest: &'a str,
        given: Option<Given<'a>>,
    },
}

struct Bound<'a> {
    entered: Option<&'a str>,
    hop: Option<Hop>,
}

pub(super) enum Answer {
    Unknown,
    Decided(Verdict<Option<Hop>>),
}

impl Accounts {
    pub(super) fn verdict(&self, user: i64) -> Option<Verdict<i64>> {
        let account = self.0.get(&user)?;
        Some(if account.is_disabled {
            Verdict::Refused(DISABLED)
        } else {
            Verdict::Allowed(user)
        })
    }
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
        let Bound { entered, hop } = match bound(generation, question) {
            Ok(found) => found,
            Err(reason) => return Answer::Decided(Verdict::Refused(reason)),
        };
        if let Who::Service(name) = actor.who {
            return Answer::Decided(match service_refusal(name, question) {
                Some(reason) => Verdict::Refused(reason),
                None => Verdict::Allowed(hop),
            });
        }
        let Some(user) = actor.who.person() else {
            return Answer::Decided(Verdict::Refused("there is no signed-in user"));
        };
        match self.accounts.verdict(user) {
            None => return Answer::Unknown,
            Some(Verdict::Refused(reason)) => return Answer::Decided(Verdict::Refused(reason)),
            Some(_) => {}
        }
        let restriction = entered.and_then(|plugin| self.restriction(actor.zone, plugin));
        Answer::Decided(match restriction {
            Some(reason) => Verdict::Refused(reason),
            None => Verdict::Allowed(hop),
        })
    }

    fn restriction(&self, zone: &str, plugin: &str) -> Option<&'static str> {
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
        None
    }
}

fn service_refusal(name: &str, question: Question<'_>) -> Option<&'static str> {
    match question {
        Question::Enter { plugin, .. } => {
            (plugin != name).then_some("a service acts only for its own plugin")
        }
        Question::Hop { .. } | Question::Use { .. } => None,
    }
}

fn active<'a>(
    generation: &'a Generation,
    plugin: &str,
    digest: &str,
) -> Result<&'a Member, &'static str> {
    generation
        .members
        .get(plugin)
        .filter(|member| member.digest == digest)
        .ok_or(NOT_ACTIVE)
}

fn bound<'a>(
    generation: &'a Generation,
    question: Question<'a>,
) -> Result<Bound<'a>, &'static str> {
    match question {
        Question::Enter { plugin, digest } => {
            active(generation, plugin, digest)?;
            Ok(Bound {
                entered: Some(plugin),
                hop: None,
            })
        }
        Question::Use {
            plugin,
            digest,
            given,
        } => {
            let member = active(generation, plugin, digest)?;
            if given.is_some_and(|given| !member.holds(given)) {
                return Err(NOT_GIVEN);
            }
            Ok(Bound {
                entered: None,
                hop: None,
            })
        }
        Question::Hop {
            consumer,
            interface,
        } => generation
            .edges
            .get(consumer)
            .and_then(|bound| bound.get(interface))
            .map(|hop| Bound {
                entered: Some(hop.provider.as_str()),
                hop: Some(hop.clone()),
            })
            .ok_or(NO_BINDING),
    }
}
