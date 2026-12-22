use acloud_core::capabilities::{NewJob, PlatformTransaction};
use acloud_runtime::{Fault, Val};

use crate::convert::{field, malformed, optional_text, text};
use crate::fault;

pub(crate) async fn events(
    transaction: &mut PlatformTransaction,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let ("publish", [name, subject]) = (function, args) else {
        return Err(malformed());
    };
    let kind = text(field(subject, "kind")?)?;
    let id = text(field(subject, "id")?)?;
    transaction
        .publish(text(name)?, kind, id)
        .await
        .map(|()| None)
        .map_err(fault)
}

fn job(value: &Val) -> Result<NewJob, Fault> {
    let run_at = match field(value, "run-at")? {
        Val::Option(None) => None,
        Val::Option(Some(found)) => match found.as_ref() {
            Val::S64(micros) => Some(*micros),
            _ => return Err(malformed()),
        },
        _ => return Err(malformed()),
    };
    Ok(NewJob {
        name: text(field(value, "name")?)?.to_owned(),
        input: text(field(value, "input")?)?.to_owned(),
        run_at,
        key: optional_text(field(value, "key")?)?.map(str::to_owned),
    })
}

pub(crate) async fn jobs(
    transaction: &mut PlatformTransaction,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("enqueue", [wanted]) => transaction
            .enqueue(job(wanted)?)
            .await
            .map(|()| None)
            .map_err(fault),
        ("cancel", [name, key]) => transaction
            .cancel(text(name)?, text(key)?)
            .await
            .map(|found| Some(Val::Bool(found)))
            .map_err(fault),
        _ => Err(malformed()),
    }
}
