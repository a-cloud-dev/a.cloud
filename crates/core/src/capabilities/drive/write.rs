use super::super::{Capabilities, CapabilityError, CapabilityResult, Invocation, Principal};
use super::{PluginEntry, node_of, refused};
use crate::Error;
use crate::capabilities::{CallBlobs, Uploader};
use crate::files::{Condition, Permissions, Put, Session};
use acloud_files::blobs::StoredBlob;

const AUTOSAVE_WINDOW_SECONDS: i64 = 15 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    Version,
    Running,
}

impl Keep {
    fn session(self) -> Option<Session> {
        match self {
            Self::Version => None,
            Self::Running => Some(Session {
                is_checkpoint: false,
                window_seconds: AUTOSAVE_WINDOW_SECONDS,
            }),
        }
    }
}

fn taken_by(invocation: &Invocation, user: i64) -> Uploader<'_> {
    Uploader {
        tenant: &invocation.tenant,
        plugin: &invocation.plugin,
        user,
    }
}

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
        let blob = self.blobs.stored(invocation, content, call).await?;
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
        self.uploads
            .used_up(taken_by(invocation, person), content)
            .await;
        Ok(PluginEntry::shown(&written.entry, true))
    }

    pub async fn replace_file(
        &self,
        invocation: &Invocation,
        id: &str,
        (content, expected, keep): (&str, &str, Keep),
        call: &CallBlobs,
    ) -> CapabilityResult<PluginEntry> {
        let person = acting(invocation)?;
        let access = self.file_access(invocation, node_of(id)?).await?;
        if access.entry.node.is_dir || !access.is_writable() {
            return Err(CapabilityError::Denied);
        }
        let blob: StoredBlob = self.blobs.stored(invocation, content, call).await?;
        let node = access.entry.node.id;
        let written = self
            .files()?
            .save_node(person, node, blob, expected, keep.session())
            .await
            .map_err(refused)?;
        self.uploads
            .used_up(taken_by(invocation, person), content)
            .await;
        Ok(PluginEntry::shown(&written.entry, true))
    }
}
