use acloud_core::capabilities::{
    CallBlobs, Capabilities, Invocation, LiveDocument, MAX_SNAPSHOT_BYTES, PlatformTransaction,
    RoomGuard, RoomRight,
};
use acloud_runtime::{Fault, FaultKind, Val};

use crate::blobs::shown;
use crate::convert::{field, list, malformed, record, subject, text};
use crate::fault;

const INLINE_STATE: usize = 512 * 1024;
const PIECE: u32 = 1024 * 1024;

pub(crate) struct Call<'a> {
    pub(crate) capabilities: &'a Capabilities,
    pub(crate) invocation: &'a Invocation,
    pub(crate) blobs: &'a mut CallBlobs,
}

pub(crate) async fn call(
    transaction: &mut PlatformTransaction,
    held: Call<'_>,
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
        ("read-stored", [about]) => {
            let (kind, id) = subject(about)?;
            let found = transaction.live_document(&kind, &id).await.map_err(fault)?;
            stored(held, found).await.map(Some)
        }
        ("seed-from", [about, blob]) => {
            let (kind, id) = subject(about)?;
            let snapshot = held.state(text(blob)?).await?;
            let seeded = transaction.seed_live_document(&kind, &id, &snapshot).await;
            seeded.map(|done| Some(Val::Bool(done))).map_err(fault)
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

impl Call<'_> {
    async fn state(&self, id: &str) -> Result<String, Fault> {
        let found = self
            .capabilities
            .blob(self.invocation, id, self.blobs)
            .await
            .map_err(fault)?;
        if found.size > MAX_SNAPSHOT_BYTES as u64 {
            let message = "a snapshot is 8 MiB at most";
            return Err(Fault::new(FaultKind::Invalid, message));
        }
        let mut bytes = Vec::new();
        while (bytes.len() as u64) < found.size {
            let range = (bytes.len() as u64, PIECE);
            let piece = self
                .capabilities
                .read_blob(self.invocation, id, range, self.blobs)
                .await
                .map_err(fault)?;
            if piece.is_empty() {
                break;
            }
            bytes.extend(piece);
        }
        String::from_utf8(bytes)
            .map_err(|_| Fault::new(FaultKind::Invalid, "the state is not text"))
    }
}

async fn stored(held: Call<'_>, mut found: LiveDocument) -> Result<Val, Fault> {
    let large = found.snapshot.take_if(|state| state.len() > INLINE_STATE);
    let large = match large {
        Some(state) => {
            let mut upload = held
                .capabilities
                .start_upload("state", "text/plain")
                .map_err(fault)?;
            upload.write(state.as_bytes()).await.map_err(fault)?;
            let made = held
                .capabilities
                .finish_upload(held.invocation, upload, held.blobs)
                .await
                .map_err(fault)?;
            Some(Box::new(shown(made)))
        }
        None => None,
    };
    Ok(record(vec![
        ("document", document(found)),
        ("large", Val::Option(large)),
    ]))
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
