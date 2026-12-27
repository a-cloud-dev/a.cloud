use std::collections::HashMap;

use crate::{AppBlobs, BlobUpload, CallBlobs, PluginBlob};
use acloud_rights::{Call as Invocation, Error as CapabilityError};
use acloud_runtime::{Fault, Lent, Val};
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, Wire, calls};
use crate::convert::{malformed, record, string};

const MAX_OPEN: usize = 16;

#[derive(Default)]
pub(crate) struct OpenBlobs {
    next: u32,
    open: HashMap<u32, BlobUpload>,
    call: CallBlobs,
}

pub(crate) fn shown(found: PluginBlob) -> Val {
    record(vec![
        ("id", string(found.id)),
        ("name", string(found.name)),
        ("media-type", string(found.media_type)),
        ("size", Val::U64(found.size)),
    ])
}

impl OpenBlobs {
    pub(crate) fn given(files: Vec<String>) -> Self {
        Self {
            call: CallBlobs::given(files),
            ..Self::default()
        }
    }

    pub(crate) fn of_call(&mut self) -> &mut CallBlobs {
        &mut self.call
    }

    fn insert(&mut self, upload: BlobUpload) -> u32 {
        self.next += 1;
        self.open.insert(self.next, upload);
        self.next
    }

    pub(crate) async fn lend(&self, blobs: &AppBlobs, by: &Invocation, id: &str) -> Option<Lent> {
        match blobs.made(by, id, &self.call).await {
            Ok(made) => made.map(|file| Lent {
                content: file.blob,
                size: u64::try_from(file.size).unwrap_or_default(),
                media_type: file.media_type,
            }),
            Err(error) => {
                tracing::warn!(%error, "a blob named by an answer cannot be found");
                None
            }
        }
    }

    pub(crate) async fn close(&mut self, blobs: &AppBlobs) {
        self.open.clear();
        if let Err(error) = blobs.close(&self.call).await {
            tracing::warn!(%error, "temporary blobs stay until they are swept");
        }
        self.call = CallBlobs::default();
    }
}

impl Wire for u64 {
    fn read(value: &Val) -> Result<Self, Fault> {
        match value {
            Val::U64(number) => Ok(*number),
            _ => Err(malformed()),
        }
    }
}

calls! { pub(crate) enum BlobCall {
    reading "get" => Get { id: String },
    reading "read" => Read { id: String, offset: u64, length: u32 },
    "keep" => Keep { id: String },
    "release" => Release { id: String },
    "[static]upload.create" => Create { name: String, media_type: String },
    "[method]upload.write" => Write { upload: u32, chunk: Vec<u8> },
    "[static]upload.finish" => Finish { upload: u32 },
} }

pub(crate) struct Blobs {
    pub(crate) blobs: AppBlobs,
}

#[async_trait]
impl Capability for Blobs {
    const ABOUT: About = About {
        name: "blobs",
        wit: include_str!("../../wit/blobs.wit"),
    };
    type Call = BlobCall;

    async fn call(&self, turn: &mut Turn<'_>, call: BlobCall) -> Answer {
        let by = turn.call;
        match call {
            BlobCall::Get { id } => {
                let found = self.blobs.find(by, &id, turn.blobs.of_call()).await?;
                Ok(Some(shown(found)))
            }
            BlobCall::Read { id, offset, length } => {
                let call = turn.blobs.of_call();
                let range = (offset, length);
                let read = self.blobs.read(by, &id, range, call).await?;
                *turn.answered = Some(read);
                Ok(None)
            }
            BlobCall::Keep { id } => {
                turn.transaction.keep(&id, turn.blobs.of_call()).await?;
                Ok(None)
            }
            BlobCall::Release { id } => {
                turn.transaction.release(&id, turn.blobs.of_call()).await?;
                Ok(None)
            }
            upload => self.upload(turn, upload).await,
        }
    }
}

fn no_upload() -> CapabilityError {
    CapabilityError::NotFound
}

impl Blobs {
    async fn upload(&self, turn: &mut Turn<'_>, call: BlobCall) -> Answer {
        let held = &mut *turn.blobs;
        match call {
            BlobCall::Create { name, media_type } => {
                if held.open.len() >= MAX_OPEN {
                    return Err(CapabilityError::Limit("16 uploads are open".into()));
                }
                let upload = self.blobs.start(&name, &media_type)?;
                Ok(Some(Val::U32(held.insert(upload))))
            }
            BlobCall::Write { upload, chunk } => {
                let open = held.open.get_mut(&upload).ok_or_else(no_upload)?;
                open.write(&chunk).await?;
                Ok(None)
            }
            BlobCall::Finish { upload } => {
                let done = held.open.remove(&upload).ok_or_else(no_upload)?;
                let found = self.blobs.finish(turn.call, done, &mut held.call).await?;
                Ok(Some(shown(found)))
            }
            _ => Err(CapabilityError::Unavailable),
        }
    }
}
