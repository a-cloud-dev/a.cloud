use super::super::{CapabilityError, CapabilityResult, Invocation, Principal};
use super::{Drive, PluginEntry, node_of, refused};
use crate::capabilities::{CallBlobs, Uploader};
use acloud_files::blobs::StoredBlob;
use acloud_files::{Clash, Condition, Draft, Permissions, Put, To, Written, put};

const AUTOSAVE_WINDOW_SECONDS: i64 = 15 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    Version,
    Running,
}

impl Keep {
    fn draft(self) -> Option<Draft> {
        match self {
            Self::Version => None,
            Self::Running => Some(Draft {
                is_checkpoint: false,
                window_seconds: AUTOSAVE_WINDOW_SECONDS,
            }),
        }
    }
}

fn taken_by(by: &Invocation, user: i64) -> Uploader<'_> {
    Uploader {
        tenant: &by.tenant,
        plugin: &by.plugin,
        user,
    }
}

fn acting(by: &Invocation) -> CapabilityResult<i64> {
    match by.principal {
        Principal::User(person) => Ok(person),
        Principal::Service(_) => Err(CapabilityError::Denied),
    }
}

impl Drive {
    async fn write(
        &self,
        person: i64,
        (to, blob): (To<'_>, &StoredBlob),
        (condition, draft): (Condition<'_>, Option<Draft>),
    ) -> CapabilityResult<Written> {
        let (db, ctx) = self.access.as_person(person);
        let new = Put {
            to,
            blob,
            mtime: None,
            checksum: None,
            condition,
            draft,
        };
        let mut tx = db.begin();
        let written = put(&mut tx, &ctx, &new).await.map_err(refused)?;
        tx.commit().await.map_err(refused)?;
        Ok(written)
    }

    pub async fn create(
        &self,
        by: &Invocation,
        (folder, name): (&str, &str),
        content: &str,
        call: &CallBlobs,
    ) -> CapabilityResult<PluginEntry> {
        let person = acting(by)?;
        let access = self.access.file_access(by, node_of(folder)?).await?;
        if !access.entry.node.is_dir || !access.is_writable() {
            return Err(CapabilityError::Denied);
        }
        access
            .entry
            .permissions
            .require(Permissions::CREATE)
            .map_err(refused)?;
        let blob = self.blobs.stored(by, content, call).await?;
        let to = To::Folder {
            id: access.entry.node.id,
            name,
            clash: Clash::Refuse,
        };
        let written = self
            .write(person, (to, &blob), (Condition::None, None))
            .await?;
        self.uploads
            .used_up(taken_by(by, person), content)
            .await;
        Ok(PluginEntry::shown(&written.entry, true))
    }

    pub async fn replace(
        &self,
        by: &Invocation,
        id: &str,
        (content, expected, keep): (&str, &str, Keep),
        call: &CallBlobs,
    ) -> CapabilityResult<PluginEntry> {
        let person = acting(by)?;
        let access = self.access.file_access(by, node_of(id)?).await?;
        if access.entry.node.is_dir || !access.is_writable() {
            return Err(CapabilityError::Denied);
        }
        let blob: StoredBlob = self.blobs.stored(by, content, call).await?;
        let node = access.entry.node.id;
        let terms = (Condition::EtagIs(expected), keep.draft());
        let written = self.write(person, (To::File(node), &blob), terms).await?;
        self.uploads
            .used_up(taken_by(by, person), content)
            .await;
        Ok(PluginEntry::shown(&written.entry, true))
    }
}
