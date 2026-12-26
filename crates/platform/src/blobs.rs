use std::collections::HashMap;

use acloud_core::capabilities::{
    BlobUpload, CallBlobs, Capabilities, Invocation, PlatformTransaction, PluginBlob,
};
use acloud_runtime::{Fault, FaultKind, Val};

use crate::convert::{bytes, list, malformed, record, string, text};
use crate::fault;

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

fn no_upload() -> Fault {
    Fault::new(FaultKind::NotFound, "")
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

    fn create(
        &mut self,
        capabilities: &Capabilities,
        name: &str,
        media_type: &str,
    ) -> Result<Val, Fault> {
        if self.open.len() >= MAX_OPEN {
            return Err(Fault::new(FaultKind::Limit, "16 uploads are open"));
        }
        let upload = capabilities.blobs.start(name, media_type).map_err(fault)?;
        self.next += 1;
        self.open.insert(self.next, upload);
        Ok(Val::U32(self.next))
    }

    async fn write(&mut self, number: u32, chunk: &[Val]) -> Result<Option<Val>, Fault> {
        let upload = self.open.get_mut(&number).ok_or_else(no_upload)?;
        upload.write(&bytes(chunk)?).await.map_err(fault)?;
        Ok(None)
    }

    async fn upload(
        &mut self,
        capabilities: &Capabilities,
        invocation: &Invocation,
        function: &str,
        args: &[Val],
    ) -> Result<Option<Val>, Fault> {
        match (function, args) {
            ("[static]upload.create", [name, media_type]) => self
                .create(capabilities, text(name)?, text(media_type)?)
                .map(Some),
            ("[method]upload.write", [Val::U32(number), chunk]) => {
                self.write(*number, list(chunk)?).await
            }
            ("[static]upload.finish", [Val::U32(number)]) => {
                let upload = self.open.remove(number).ok_or_else(no_upload)?;
                capabilities
                    .blobs
                    .finish(invocation, upload, &mut self.call)
                    .await
                    .map(|found| Some(shown(found)))
                    .map_err(fault)
            }
            _ => Err(malformed()),
        }
    }

    pub(crate) async fn call(
        &mut self,
        capabilities: &Capabilities,
        invocation: &Invocation,
        transaction: &mut PlatformTransaction,
        function: &str,
        args: &[Val],
    ) -> Result<Option<Val>, Fault> {
        match (function, args) {
            ("get", [id]) => capabilities
                .blobs
                .find(invocation, text(id)?, &self.call)
                .await
                .map(|found| Some(shown(found)))
                .map_err(fault),
            ("read", [id, Val::U64(offset), Val::U32(length)]) => {
                let range = (*offset, *length);
                let read = capabilities
                    .blobs
                    .read(invocation, text(id)?, range, &self.call)
                    .await
                    .map_err(fault)?;
                Ok(Some(Val::List(read.into_iter().map(Val::U8).collect())))
            }
            ("keep", [id]) => transaction
                .keep(text(id)?, &self.call)
                .await
                .map(|()| None)
                .map_err(fault),
            ("release", [id]) => transaction
                .release(text(id)?, &mut self.call)
                .await
                .map(|()| None)
                .map_err(fault),
            _ => self.upload(capabilities, invocation, function, args).await,
        }
    }

    pub(crate) async fn close(&mut self, capabilities: &Capabilities) {
        self.open.clear();
        if let Err(error) = capabilities.blobs.close(&self.call).await {
            tracing::warn!(%error, "temporary blobs stay until they are swept");
        }
        self.call = CallBlobs::default();
    }
}
