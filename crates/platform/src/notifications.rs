use std::collections::BTreeMap;

use acloud_core::capabilities::{Notice, PlatformTransaction};
use acloud_runtime::{Fault, Val};

use crate::convert::{field, list, malformed, optional_text, subject, subjects, text, texts};
use crate::fault;

fn arguments(value: &Val) -> Result<BTreeMap<String, String>, Fault> {
    list(value)?
        .iter()
        .map(|pair| match pair {
            Val::Tuple(parts) => match parts.as_slice() {
                [name, value] => Ok((text(name)?.to_owned(), text(value)?.to_owned())),
                _ => Err(malformed()),
            },
            _ => Err(malformed()),
        })
        .collect()
}

fn notice(value: &Val) -> Result<Notice, Fault> {
    Ok(Notice {
        kind: text(field(value, "kind")?)?.to_owned(),
        about: subjects(field(value, "about")?)?,
        path: text(field(value, "path")?)?.to_owned(),
        arguments: arguments(field(value, "arguments")?)?,
        key: optional_text(field(value, "key")?)?.map(str::to_owned),
    })
}

pub(crate) async fn call(
    transaction: &mut PlatformTransaction,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("send", [recipients, wanted]) => transaction
            .notify(&texts(recipients)?, &notice(wanted)?)
            .await
            .map(|count| Some(Val::U32(count)))
            .map_err(fault),
        ("withdraw", [about]) => {
            let (kind, id) = subject(about)?;
            transaction
                .withdraw(&kind, &id)
                .await
                .map(|()| None)
                .map_err(fault)
        }
        _ => Err(malformed()),
    }
}
