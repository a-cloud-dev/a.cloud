use acloud_base::Tx;
use acloud_people::gone::{Receiver, receiver};
use acloud_rights::resources::{
    Gone, Leaves, Resource, Thing, ThingPage, leave_later, new_owner, noted,
};
use acloud_rights::{Call, Error, Result as CapabilityResult};
use acloud_runtime::{Fault, Val};
use async_trait::async_trait;

use super::{decided, held_back, settled, told};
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
    turn: &Turn<'_>,
    (event, after, limit): (&str, Option<String>, u32),
) -> CapabilityResult<Val> {
    let left = told(tx, turn.call, event).await?;
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    if !(1..=MAX_THINGS).contains(&limit) {
        return Err(Error::Limit(format!(
            "a page holds 1 to {MAX_THINGS} things"
        )));
    }
    let after = after.map_or(Ok(0), |after| number(&after, "a page"))?;
    let mut page = left.things(tx.conn().await?, after, limit).await?;
    page.things
        .retain(|one| !turn.transaction.holds(&one.kind, &one.id));
    Ok(shown_page(page))
}

fn unheld(turn: &Turn<'_>, thing: &Resource) -> CapabilityResult<()> {
    if turn.transaction.holds(&thing.kind, &thing.id) {
        return Err(Error::Invalid(
            "a change of this thing waits for the commit: save first".into(),
        ));
    }
    Ok(())
}

async fn give_up(
    tx: &mut Tx,
    turn: &mut Turn<'_>,
    event: String,
    (thing, gone): (Resource, Gone),
) -> CapabilityResult<()> {
    let by = turn.call;
    let left = told(tx, by, &event).await?;
    if turn.transaction.is_open() {
        let asked = (thing, gone);
        return turn.transaction.pend_left(left, event, asked).await;
    }
    let done = match gone {
        Gone::HandOver { to } => left.hand_over(tx.conn().await?, &thing, to).await?,
        Gone::LetGo => left.let_go(tx.conn().await?, &thing).await?,
    };
    noted(tx.conn().await?, by, done).await?;
    match gone {
        Gone::HandOver { .. } => Ok(()),
        Gone::LetGo => forget_about(tx, &by.tenant, &thing).await,
    }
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
    turn: &Turn<'_>,
    event: &str,
    about: (Resource, Leaves),
) -> CapabilityResult<()> {
    let by = turn.call;
    unheld(turn, &about.0)?;
    match leave(&mut tx, by, Some(event), about).await {
        Err(full @ Error::Limit(_)) => {
            held_back(&mut tx, by, event).await?;
            tx.commit().await?;
            Err(full)
        }
        Ok(()) => Ok(tx.commit().await?),
        Err(error) => Err(error),
    }
}

async fn leave_outside(
    tx: &mut Tx,
    turn: &Turn<'_>,
    about: (Resource, Leaves),
) -> CapabilityResult<()> {
    unheld(turn, &about.0)?;
    leave(tx, turn.call, None, about).await
}

async fn confirmed(tx: &mut Tx, turn: &Turn<'_>, event: &str) -> CapabilityResult<()> {
    unheld(turn, &decided(tx, turn.call, event).await?.0)?;
    settled(tx, turn.call, event).await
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
            } => {
                let asked = (event.as_str(), after, limit);
                Some(things(&mut tx, turn, asked).await?)
            }
            FarewellCall::HandOver {
                event,
                kind,
                id,
                person,
            } => {
                let to = number(&person, "a person")?;
                let asked = (thing(by, kind, id), Gone::HandOver { to });
                give_up(&mut tx, turn, event, asked).await?;
                None
            }
            FarewellCall::Unregister { event, kind, id } => {
                let asked = (thing(by, kind, id), Gone::LetGo);
                give_up(&mut tx, turn, event, asked).await?;
                None
            }
            FarewellCall::Leave {
                event,
                kind,
                id,
                leaves,
            } => {
                let about = (thing(by, kind, id), leaves);
                return leave_in_event(tx, turn, &event, about).await.map(|()| None);
            }
            FarewellCall::LeaveLater { kind, id, leaves } => {
                leave_outside(&mut tx, turn, (thing(by, kind, id), leaves)).await?;
                None
            }
            FarewellCall::NewOwner { event } => {
                let (thing, _) = decided(&mut tx, by, &event).await?;
                let owner = new_owner(tx.conn().await?, by, &thing).await?;
                Some(optional(owner.map(|id| string(id.to_string()))))
            }
            FarewellCall::Settled { event } => {
                confirmed(&mut tx, turn, &event).await?;
                None
            }
        };
        tx.commit().await?;
        Ok(answer)
    }
}
