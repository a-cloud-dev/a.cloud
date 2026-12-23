use super::super::{Capabilities, CapabilityError, CapabilityResult, Invocation, Principal};
use super::{PluginEntry, node_of, refused};
use crate::Error;
use crate::blobs::StoredBlob;
use crate::capabilities::CallBlobs;
use crate::files::{Condition, Permissions, Put, Session};

const KEEPS_EVERY_VERSION: Session = Session {
    is_checkpoint: true,
    window_seconds: 0,
};

fn acting(invocation: &Invocation) -> CapabilityResult<i64> {
    match invocation.principal {
        Principal::User(person) => Ok(person),
        Principal::Service(_) => Err(CapabilityError::Denied),
    }
}

impl Capabilities {
    pub async fn create_file(
        &self,
        invocation: &Invocation,
        (folder, name): (&str, &str),
        content: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<PluginEntry> {
        let person = acting(invocation)?;
        let access = self.file_access(invocation, node_of(folder)?).await?;
        if !access.entry.node.is_dir || !access.is_writable() {
            return Err(CapabilityError::Denied);
        }
        access
            .entry
            .permissions
            .require(Permissions::CREATE)
            .map_err(refused)?;
        let blob = self.stored(invocation, content, call).await?;
        let put = Put {
            condition: Condition::MustNotExist,
            ..Put::new(access.entry.node.id, name, blob)
        };
        let written = self
            .files()?
            .put(person, put)
            .await
            .map_err(|error| match error {
                Error::Changed => CapabilityError::Conflict("the name is taken".into()),
                other => refused(other),
            })?;
        Ok(PluginEntry::shown(&written.entry, true))
    }

    pub async fn replace_file(
        &self,
        invocation: &Invocation,
        id: &str,
        (content, expected): (&str, &str),
        call: &CallBlobs,
    ) -> CapabilityResult<PluginEntry> {
        let person = acting(invocation)?;
        let access = self.file_access(invocation, node_of(id)?).await?;
        if access.entry.node.is_dir || !access.is_writable() {
            return Err(CapabilityError::Denied);
        }
        let blob: StoredBlob = self.stored(invocation, content, call).await?;
        let node = access.entry.node.id;
        let written = self
            .files()?
            .save_node(person, node, blob, expected, KEEPS_EVERY_VERSION)
            .await
            .map_err(refused)?;
        Ok(PluginEntry::shown(&written.entry, true))
    }
}
