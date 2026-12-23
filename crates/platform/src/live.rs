use acloud_core::capabilities::{LiveDocument, PlatformTransaction};
use acloud_runtime::{Fault, Val};

use crate::convert::{malformed, subject, text};
use crate::fault;

pub(crate) async fn call(
    transaction: &mut PlatformTransaction,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("changed", [about]) => {
            let (kind, id) = subject(about)?;
            transaction
                .changed(&kind, &id)
                .await
                .map(|()| None)
                .map_err(fault)
        }
        ("read", [about]) => {
            let (kind, id) = subject(about)?;
            let found = transaction.live_document(&kind, &id).await;
            found.map(|found| Some(document(found))).map_err(fault)
        }
        ("seed", [about, snapshot]) => {
            let (kind, id) = subject(about)?;
            let seeded = transaction
                .seed_live_document(&kind, &id, text(snapshot)?)
                .await;
            seeded.map(|done| Some(Val::Bool(done))).map_err(fault)
        }
        ("revert", [about]) => {
            let (kind, id) = subject(about)?;
            let reverted = transaction.revert_live_document(&kind, &id).await;
            reverted.map(|done| Some(Val::Bool(done))).map_err(fault)
        }
        ("clear", [about]) => {
            let (kind, id) = subject(about)?;
            let cleared = transaction.clear_live_document(&kind, &id).await;
            cleared.map(|()| None).map_err(fault)
        }
        _ => Err(malformed()),
    }
}

fn document(found: LiveDocument) -> Val {
    let count = |number: i64| Val::U64(u64::try_from(number).unwrap_or_default());
    let shown = |value: Option<String>| Val::Option(value.map(|one| Box::new(Val::String(one))));
    Val::Record(vec![
        ("version".into(), count(found.version)),
        ("snapshot".into(), shown(found.snapshot)),
        ("snapshot-version".into(), count(found.snapshot_version)),
        (
            "snapshot-by".into(),
            shown(found.snapshot_by.map(|person| person.to_string())),
        ),
    ])
}
