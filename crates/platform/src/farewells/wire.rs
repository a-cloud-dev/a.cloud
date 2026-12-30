use acloud_base::Tx;
use acloud_people::gone::{Receiver, receiver};
use acloud_rights::resources::{Leaves, Resource, Thing, ThingPage, leave_later, new_owner};
use acloud_rights::{Call, Error, Result as CapabilityResult};
use acloud_runtime::{Fault, Val};
use async_trait::async_trait;

use super::{decided, settled, told};
use crate::Host;
use crate::access::entry;
use crate::capability::{About, Answer, Capability, Turn, Wire, calls};
use crate::convert::{
    case, field, listed, malformed, optional, optional_value, record, string, text,
};
use crate::search::indexing::forget_about;

const MAX_THINGS: usize = 100;

calls! { pub(crate) enum FarewellCall {
    reading "given-to" => GivenTo { event: String },
    reading "things" => Things { event: String, after: Option<String>, limit: u32 },
    "hand-over" => HandOver { event: String, kind: String, id: String, person: String },
    "unregister" => Unregister { event: String, kind: String, id: String },
    "leave" => Leave { event: String, kind: String, id: String, leaves: Leaves },
    "leave-later" => LeaveLater { kind: String, id: String, leaves: Leaves },
    reading "new-owner" => NewOwner { event: String },
    "settled" => Settled { event: String },
} }

impl Wire for Leaves {
    fn read(value: &Val) -> Result<Self, Fault> {
        let size = match optional_value(field(value, "size")?)? {
            Some(Val::U64(size)) => Some(*size),
            Some(_) => return Err(malformed()),
            None => None,
        };
        Ok(Self {
            name: text(field(value, "name")?)?.to_owned(),
            size,
        })
    }
}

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

async fn things(
    tx: &mut Tx,
    by: &Call,
    (event, after, limit): (&str, Option<String>, u32),
) -> CapabilityResult<Val> {
    let left = told(tx, by, event).await?;
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    if !(1..=MAX_THINGS).contains(&limit) {
        return Err(Error::Limit(format!(
            "a page holds 1 to {MAX_THINGS} things"
        )));
    }
    let after = after.map_or(Ok(0), |after| number(&after, "a page"))?;
    Ok(shown_page(
        left.things(tx.conn().await?, after, limit).await?,
    ))
}

async fn leave(
    tx: &mut Tx,
    by: &Call,
    event: Option<&str>,
    (thing, leaves): (Resource, Leaves),
) -> CapabilityResult<()> {
    match event {
        Some(event) => {
            let left = told(tx, by, event).await?;
            left.leave(tx.conn().await?, &thing, &leaves).await?;
        }
        None => leave_later(tx.conn().await?, by, &thing, &leaves).await?,
    }
    forget_about(tx, &by.tenant, &thing).await
}

async fn leave_in_event(
    mut tx: Tx,
    by: &Call,
    event: &str,
    (thing, leaves): (Resource, Leaves),
) -> CapabilityResult<()> {
    match leave(&mut tx, by, Some(event), (thing.clone(), leaves)).await {
        Err(full @ Error::Limit(_)) => {
            let left = told(&mut tx, by, event).await?;
            left.hold_back(tx.conn().await?, &thing).await?;
            tx.commit().await?;
            Err(full)
        }
        Ok(()) => Ok(tx.commit().await?),
        Err(error) => Err(error),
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
        turn.refuse_guests()?;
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
            } => Some(things(&mut tx, by, (&event, after, limit)).await?),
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
            FarewellCall::Leave {
                event,
                kind,
                id,
                leaves,
            } => {
                let about = (thing(by, kind, id), leaves);
                return leave_in_event(tx, by, &event, about).await.map(|()| None);
            }
            FarewellCall::LeaveLater { kind, id, leaves } => {
                leave(&mut tx, by, None, (thing(by, kind, id), leaves)).await?;
                None
            }
            FarewellCall::NewOwner { event } => {
                let (thing, _) = decided(&mut tx, by, &event).await?;
                let owner = new_owner(tx.conn().await?, by, &thing).await?;
                Some(optional(owner.map(|id| string(id.to_string()))))
            }
            FarewellCall::Settled { event } => {
                settled(&mut tx, by, &event).await?;
                None
            }
        };
        tx.commit().await?;
        Ok(answer)
    }
}
