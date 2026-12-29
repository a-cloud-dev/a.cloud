use acloud_people::gone::{Receiver, receiver};
use acloud_rights::resources::{Resource, Thing, ThingPage};
use acloud_rights::{Call, Error, Result as CapabilityResult};
use acloud_runtime::Val;
use async_trait::async_trait;

use super::told;
use crate::Host;
use crate::access::entry;
use crate::capability::{About, Answer, Capability, Turn, calls};
use crate::convert::{case, listed, optional, record, string};
use crate::search::indexing::forget_about;

const MAX_THINGS: usize = 100;

calls! { pub(crate) enum FarewellCall {
    reading "given-to" => GivenTo { event: String },
    reading "things" => Things { event: String, after: Option<String>, limit: u32 },
    "hand-over" => HandOver { event: String, kind: String, id: String, person: String },
    "unregister" => Unregister { event: String, kind: String, id: String },
} }

pub(crate) struct Farewells {
    pub(crate) host: Host,
}

fn shown_receiver(found: Receiver) -> Val {
    match found {
        Receiver::Person(id) => case("person", string(id.to_string())),
        Receiver::TeamFolder(id) => case("team-folder", string(id.to_string())),
        Receiver::Nobody => Val::Variant("nobody".to_owned(), None),
    }
}

fn shown_thing(thing: Thing) -> Val {
    record(vec![
        ("kind", string(thing.kind)),
        ("id", string(thing.id)),
        ("is-owned", Val::Bool(thing.is_owned)),
        ("shares", listed(thing.shares, entry)),
    ])
}

fn shown_page(page: ThingPage) -> Val {
    record(vec![
        ("things", listed(page.things, shown_thing)),
        (
            "next",
            optional(page.next.map(|next| string(next.to_string()))),
        ),
    ])
}

fn number(text: &str, what: &str) -> CapabilityResult<i64> {
    text.parse()
        .map_err(|_| Error::Invalid(format!("this is not {what}")))
}

fn thing(by: &Call, kind: String, id: String) -> Resource {
    Resource {
        owner: by.plugin.clone(),
        kind,
        id,
    }
}

#[async_trait]
impl Capability for Farewells {
    const ABOUT: About = About {
        name: "farewells",
        wit: include_str!("../../wit/farewells.wit"),
    };
    type Call = FarewellCall;

    async fn call(&self, turn: &mut Turn<'_>, call: FarewellCall) -> Answer {
        let by = turn.call;
        let mut tx = self.host.begin();
        let answer = match call {
            FarewellCall::GivenTo { event } => {
                let left = told(&mut tx, by, &event).await?;
                Some(shown_receiver(
                    receiver(tx.conn().await?, left.person).await?,
                ))
            }
            FarewellCall::Things {
                event,
                after,
                limit,
            } => {
                let left = told(&mut tx, by, &event).await?;
                let limit = usize::try_from(limit).unwrap_or(usize::MAX);
                if !(1..=MAX_THINGS).contains(&limit) {
                    return Err(Error::Limit(format!(
                        "a page holds 1 to {MAX_THINGS} things"
                    )));
                }
                let after = after.map_or(Ok(0), |after| number(&after, "a page"))?;
                Some(shown_page(
                    left.things(tx.conn().await?, after, limit).await?,
                ))
            }
            FarewellCall::HandOver {
                event,
                kind,
                id,
                person,
            } => {
                let left = told(&mut tx, by, &event).await?;
                let to = number(&person, "a person")?;
                let thing = thing(by, kind, id);
                left.hand_over(tx.conn().await?, &thing, to).await?;
                None
            }
            FarewellCall::Unregister { event, kind, id } => {
                let left = told(&mut tx, by, &event).await?;
                let thing = thing(by, kind, id);
                left.let_go(tx.conn().await?, &thing).await?;
                forget_about(&mut tx, &by.tenant, &thing).await?;
                None
            }
        };
        tx.commit().await?;
        Ok(answer)
    }
}
