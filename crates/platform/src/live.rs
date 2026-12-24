use acloud_core::capabilities::{LiveDocument, PlatformTransaction, RoomGuard, RoomRight};
use acloud_runtime::{Fault, Val};

use crate::convert::{field, list, malformed, subject, text};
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
        ("tell", [name, news]) => transaction
            .tell(text(name)?, text(news)?)
            .await
            .map(|()| None)
            .map_err(fault),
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
        ("guard", [about, read, write]) => {
            let (kind, id) = subject(about)?;
            let guard = RoomGuard {
                read: lists(read)?,
                write: lists(write)?,
            };
            let guarded = transaction.guard_live_room(&kind, &id, &guard).await;
            guarded.map(|()| None).map_err(fault)
        }
        ("clear", [about]) => {
            let (kind, id) = subject(about)?;
            let cleared = transaction.clear_live_document(&kind, &id).await;
            cleared.map(|()| None).map_err(fault)
        }
        _ => Err(malformed()),
    }
}

fn lists(value: &Val) -> Result<Vec<Vec<RoomRight>>, Fault> {
    list(value)?
        .iter()
        .map(|choices| list(choices)?.iter().map(right).collect())
        .collect()
}

fn right(value: &Val) -> Result<RoomRight, Fault> {
    let (kind, id) = subject(field(value, "about")?)?;
    let action = text(field(value, "action")?)?.to_owned();
    Ok(RoomRight { kind, id, action })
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
