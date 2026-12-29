use crate::Host;
use acloud_people::gone::Standing;
use acloud_rights::identity;
use acloud_rights::identity::{Actor, ActorKind, Person};
use acloud_runtime::Val;
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, calls};
use crate::convert::{listed, optional, record, string};

calls! { pub(crate) enum IdentityCall {
    reading "current" => Current {},
    reading "lookup" => Lookup { ids: Vec<String> },
    reading "standing-of" => StandingOf { ids: Vec<String> },
    reading "caller" => Caller {},
} }

fn actor(actor: Actor) -> Val {
    let kind = match actor.kind {
        ActorKind::User => "user",
        ActorKind::Service => "service",
    };
    record(vec![
        ("id", string(actor.id)),
        ("account", optional(actor.account.map(string))),
        ("display-name", string(actor.display_name)),
        ("language", optional(actor.language.map(string))),
        ("time-zone", optional(actor.time_zone.map(string))),
        ("kind", Val::Enum(kind.into())),
    ])
}

fn person(person: Person) -> Val {
    record(vec![
        ("id", string(person.id)),
        ("display-name", string(person.display_name)),
    ])
}

const fn standing(found: Standing) -> &'static str {
    match found {
        Standing::Active => "active",
        Standing::Away => "away",
        Standing::Gone => "gone",
        Standing::Unknown => "unknown",
    }
}

pub(crate) struct Identity {
    pub(crate) host: Host,
}

#[async_trait]
impl Capability for Identity {
    const ABOUT: About = About {
        name: "identity",
        wit: include_str!("../../wit/identity.wit"),
    };
    type Call = IdentityCall;

    async fn call(&self, turn: &mut Turn<'_>, call: IdentityCall) -> Answer {
        Ok(Some(match call {
            IdentityCall::Current {} => {
                let found = identity::actor(self.host.rights(), turn.call, turn.named);
                actor(found.await?)
            }
            IdentityCall::Lookup { ids } => {
                let people = identity::people(self.host.rights(), turn.call, &ids).await?;
                Val::List(people.into_iter().map(person).collect())
            }
            IdentityCall::StandingOf { ids } => {
                let found = identity::standing_of(self.host.rights(), turn.call, &ids).await?;
                listed(found, |one| Val::Enum(standing(one).into()))
            }
            IdentityCall::Caller {} => optional(turn.caller.map(|one| string(one.to_owned()))),
        }))
    }
}
