use crate::live::{LiveDocument, MAX_SNAPSHOT_BYTES};
use crate::{AppBlobs, CallBlobs};
use acloud_rights::resources::{RoomGuard, RoomRight};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};
use acloud_runtime::{Fault, Val};
use async_trait::async_trait;

use crate::blobs::wire::shown;
use crate::capability::{About, Answer, Capability, Turn, Wire, calls};
use crate::convert::{field, list, subject, subjects, text};

const INLINE_STATE: usize = 512 * 1024;
const PIECE: u32 = 1024 * 1024;

impl Wire for Vec<(String, String)> {
    fn read(value: &Val) -> Result<Self, Fault> {
        subjects(value)
    }
}

impl Wire for Vec<Vec<RoomRight>> {
    fn read(value: &Val) -> Result<Self, Fault> {
        lists(value)
    }
}

calls! { pub(crate) enum LiveCall {
    "changed" => Changed { about: (String, String) },
    "tell" => Tell { name: String, news: String },
    "changed-all" => ChangedAll { about: Vec<(String, String)> },
    reading "read" => Read { about: (String, String) },
    "seed" => Seed { about: (String, String), blob: String },
    "revert" => Revert { about: (String, String) },
    "guard" => Guard { about: (String, String), read: Vec<Vec<RoomRight>>, write: Vec<Vec<RoomRight>> },
    "clear" => Clear { about: (String, String) },
} }

pub(crate) struct Live {
    pub(crate) blobs: AppBlobs,
}

#[async_trait]
impl Capability for Live {
    const ABOUT: About = About {
        name: "live",
        wit: include_str!("../../wit/live.wit"),
    };
    type Call = LiveCall;

    async fn call(&self, turn: &mut Turn<'_>, call: LiveCall) -> Answer {
        match call {
            LiveCall::Read { about: (kind, id) } => {
                let found = turn.transaction.live_document(&kind, &id).await?;
                let blobs = turn.blobs.of_call();
                Ok(Some(self.answered(turn.call, blobs, found).await?))
            }
            LiveCall::Seed {
                about: (kind, id),
                blob,
            } => {
                let blobs = turn.blobs.of_call();
                let snapshot = self.state(turn.call, blobs, &blob).await?;
                let seeded = turn
                    .transaction
                    .seed_live_document(&kind, &id, &snapshot)
                    .await?;
                Ok(Some(Val::Bool(seeded)))
            }
            LiveCall::Revert { about: (kind, id) } => {
                let reverted = turn.transaction.revert_live_document(&kind, &id).await?;
                Ok(Some(Val::Bool(reverted)))
            }
            change => {
                told(turn, change).await?;
                Ok(None)
            }
        }
    }
}

async fn told(turn: &mut Turn<'_>, change: LiveCall) -> CapabilityResult<()> {
    let transaction = &mut *turn.transaction;
    match change {
        LiveCall::Changed { about: (kind, id) } => transaction.changed(&kind, &id).await,
        LiveCall::Tell { name, news } => transaction.tell(&name, &news).await,
        LiveCall::ChangedAll { about } => transaction.changed_all(&about).await,
        LiveCall::Guard {
            about: (kind, id),
            read,
            write,
        } => {
            let guard = RoomGuard { read, write };
            transaction.guard_live_room(&kind, &id, &guard).await
        }
        LiveCall::Clear { about: (kind, id) } => transaction.clear_live_document(&kind, &id).await,
        _ => Err(CapabilityError::Unavailable),
    }
}

impl Live {
    async fn state(&self, by: &Invocation, call: &CallBlobs, id: &str) -> CapabilityResult<String> {
        let found = self.blobs.find(by, id, call).await?;
        if found.size > MAX_SNAPSHOT_BYTES as u64 {
            let message = "a snapshot is 8 MiB at most";
            return Err(CapabilityError::Invalid(message.into()));
        }
        let mut bytes = Vec::new();
        while (bytes.len() as u64) < found.size {
            let range = (bytes.len() as u64, PIECE);
            let piece = self.blobs.read(by, id, range, call).await?;
            if piece.is_empty() {
                break;
            }
            bytes.extend(piece);
        }
        String::from_utf8(bytes)
            .map_err(|_| CapabilityError::Invalid("the state is not text".into()))
    }

    async fn answered(
        &self,
        by: &Invocation,
        call: &mut CallBlobs,
        mut found: LiveDocument,
    ) -> CapabilityResult<Val> {
        let large = found.snapshot.take_if(|state| state.len() > INLINE_STATE);
        let large = match large {
            Some(state) => {
                let mut upload = self.blobs.start("state", "text/plain")?;
                upload.write(state.as_bytes()).await?;
                let made = self.blobs.finish(by, upload, call).await?;
                Some(Box::new(shown(made)))
            }
            None => None,
        };
        Ok(document(found, Val::Option(large)))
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

fn document(found: LiveDocument, large: Val) -> Val {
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
        ("large".into(), large),
    ])
}
