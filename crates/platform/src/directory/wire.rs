use crate::{Party, PartyRef, Position};
use acloud_runtime::{Fault, Val};
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, Wire, calls};
use crate::convert::{field, list, malformed, optional, record, string, text};

const USER: &str = "user";
const GROUP: &str = "group";

fn party(found: Party) -> Val {
    let kind = if found.is_group { GROUP } else { USER };
    record(vec![
        ("kind", Val::Enum(kind.to_owned())),
        ("id", string(found.id)),
        ("name", string(found.name)),
    ])
}

fn position(found: Position) -> Val {
    record(vec![
        ("title", string(found.title)),
        ("department", string(found.department)),
    ])
}

fn parties(found: Vec<Party>) -> Option<Val> {
    Some(Val::List(found.into_iter().map(party).collect()))
}

fn each<T>(found: Vec<Option<T>>, shown: fn(T) -> Val) -> Option<Val> {
    let answers = found.into_iter().map(|one| optional(one.map(shown)));
    Some(Val::List(answers.collect()))
}

fn wanted(value: &Val) -> Result<PartyRef, Fault> {
    let is_group = match field(value, "kind")? {
        Val::Enum(kind) if kind == GROUP => true,
        Val::Enum(kind) if kind == USER => false,
        _ => return Err(malformed()),
    };
    Ok(PartyRef {
        is_group,
        id: text(field(value, "id")?)?.to_owned(),
    })
}

impl Wire for Vec<PartyRef> {
    fn read(value: &Val) -> Result<Self, Fault> {
        list(value)?.iter().map(wanted).collect()
    }
}

calls! { pub(crate) enum DirectoryCall {
    reading "find" => Find { needle: String, limit: u32 },
    reading "lookup" => Lookup { asked: Vec<PartyRef> },
    reading "members" => Members { group: String, after: Option<String>, limit: u32 },
    reading "accounts" => Accounts { people: Vec<String> },
    reading "time-zones" => TimeZones { people: Vec<String> },
    reading "positions" => Positions { people: Vec<String> },
    reading "by-address" => ByAddress { addresses: Vec<String> },
} }

pub(crate) struct Directory {
    pub(crate) directory: super::Directory,
}

#[async_trait]
impl Capability for Directory {
    const ABOUT: About = About {
        name: "directory",
        wit: include_str!("../../wit/directory.wit"),
    };
    type Call = DirectoryCall;

    async fn call(&self, turn: &mut Turn<'_>, call: DirectoryCall) -> Answer {
        let by = turn.call;
        Ok(match call {
            DirectoryCall::Find { needle, limit } => {
                parties(self.directory.find(by, &needle, limit).await?)
            }
            DirectoryCall::Lookup { asked } => parties(self.directory.lookup(by, &asked).await?),
            DirectoryCall::Members {
                group,
                after,
                limit,
            } => {
                let after = after.as_deref();
                parties(self.directory.members(by, &group, after, limit).await?)
            }
            DirectoryCall::Accounts { people } => {
                each(self.directory.accounts(by, &people).await?, string)
            }
            DirectoryCall::TimeZones { people } => {
                each(self.directory.time_zones(by, &people).await?, string)
            }
            DirectoryCall::Positions { people } => {
                turn.refuse_guests()?;
                each(self.directory.positions(by, &people).await?, position)
            }
            DirectoryCall::ByAddress { addresses } => {
                each(self.directory.by_address(by, &addresses).await?, party)
            }
        })
    }
}
