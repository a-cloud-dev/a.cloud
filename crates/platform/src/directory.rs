use acloud_core::capabilities::{Capabilities, Invocation, Party, PartyRef};
use acloud_runtime::{Fault, Val};

use crate::convert::{field, list, malformed, optional, record, string, text, texts};
use crate::fault;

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

pub(crate) async fn call(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("find", [needle, Val::U32(limit)]) => capabilities
            .directory
            .find(invocation, text(needle)?, *limit)
            .await
            .map(parties)
            .map_err(fault),
        ("lookup", [asked]) => {
            let asked = list(asked)?
                .iter()
                .map(wanted)
                .collect::<Result<Vec<_>, _>>()?;
            capabilities
                .directory
                .lookup(invocation, &asked)
                .await
                .map(parties)
                .map_err(fault)
        }
        ("members", [group, Val::Option(after), Val::U32(limit)]) => {
            let after = after.as_deref().map(text).transpose()?;
            capabilities
                .directory
                .members(invocation, text(group)?, after, *limit)
                .await
                .map(parties)
                .map_err(fault)
        }
        ("accounts", [people]) => capabilities
            .directory
            .accounts(invocation, &texts(people)?)
            .await
            .map(|found| each(found, string))
            .map_err(fault),
        ("by-address", [addresses]) => capabilities
            .directory
            .by_address(invocation, &texts(addresses)?)
            .await
            .map(|found| each(found, party))
            .map_err(fault),
        _ => Err(malformed()),
    }
}
