use crate::blobs::MAX_UPLOAD_BYTES;
use crate::files::rewriting::{Rewriting, forget};
use crate::files::{Drive, PluginEntry, node_of, refused};
use crate::{CallBlobs, Uploader};
use acloud_base::Error;
use acloud_base::secret::unix_now;
use acloud_files::blobs::StoredBlob;
use acloud_files::{
    Clash, Condition, Draft, Node, Permissions, Put, To, Written, put, require_admitted,
};
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Principal, Result as CapabilityResult,
};

struct Changing {
    person: i64,
    node: Node,
    upload: StoredBlob,
}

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

fn require_fitting(file: &Changing, kept: u64) -> CapabilityResult<()> {
    if kept > file.node.size.unsigned_abs() {
        return Err(CapabilityError::Invalid(
            "the file is shorter than what is kept".into(),
        ));
    }
    if kept.saturating_add(file.upload.size.unsigned_abs()) > MAX_UPLOAD_BYTES {
        return Err(CapabilityError::Limit("a file has 256 MiB at most".into()));
    }
    Ok(())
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
        self.uploads.used_up(taken_by(by, person), content).await;
        Ok(PluginEntry::shown(&written.entry, true))
    }

    async fn changing(
        &self,
        by: &Invocation,
        id: &str,
        call: (&str, &CallBlobs),
    ) -> CapabilityResult<Changing> {
        let person = acting(by)?;
        let access = self.access.file_access(by, node_of(id)?).await?;
        if access.entry.node.is_dir || !access.is_writable() {
            return Err(CapabilityError::Denied);
        }
        let (upload, uploads) = call;
        Ok(Changing {
            person,
            node: access.entry.node,
            upload: self.blobs.stored(by, upload, uploads).await?,
        })
    }

    pub async fn replace(
        &self,
        by: &Invocation,
        id: &str,
        (content, expected, keep): (&str, &str, Keep),
        call: &CallBlobs,
    ) -> CapabilityResult<PluginEntry> {
        let file = self.changing(by, id, (content, call)).await?;
        let to = (To::File(file.node.id), &file.upload);
        let terms = (Condition::EtagIs(expected), keep.draft());
        let written = self.write(file.person, to, terms).await?;
        self.uploads
            .used_up(taken_by(by, file.person), content)
            .await;
        Ok(PluginEntry::shown(&written.entry, true))
    }

    pub async fn replace_end(
        &self,
        by: &Invocation,
        id: &str,
        (kept, end): (u64, &str),
        (expected, keep): (&str, Keep),
        call: &CallBlobs,
    ) -> CapabilityResult<PluginEntry> {
        let file = self.changing(by, id, (end, call)).await?;
        if file.node.etag != expected {
            return Err(refused(Error::Changed));
        }
        require_fitting(&file, kept)?;
        let size = file.upload.size.saturating_add_unsigned(kept);
        let condition = Condition::EtagIs(expected);
        self.require_admitted(&file, size, condition).await?;
        let of = (file.person, size);
        let rewriting = Rewriting::begin(&self.access.db, &self.rewrites, of).await?;
        let joining = async {
            self.changing(by, id, (end, call)).await?;
            self.require_admitted(&file, size, condition).await?;
            self.joined(&file, kept, (condition, keep.draft())).await
        };
        let written = match rewriting.during(joining).await {
            Ok(written) => written,
            Err(error) => {
                rewriting.give_back().await;
                return Err(error);
            }
        };
        rewriting.finish().await;
        self.uploads.used_up(taken_by(by, file.person), end).await;
        Ok(PluginEntry::shown(&written.entry, true))
    }

    async fn require_admitted(
        &self,
        file: &Changing,
        size: i64,
        condition: Condition<'_>,
    ) -> CapabilityResult<()> {
        let (db, ctx) = self.access.as_person(file.person);
        let mut tx = db.begin();
        let checked = require_admitted(&mut tx, &ctx, (file.node.id, size), condition);
        checked.await.map_err(refused)
    }

    async fn joined(
        &self,
        file: &Changing,
        kept: u64,
        terms: (Condition<'_>, Option<Draft>),
    ) -> CapabilityResult<Written> {
        let start = file.node.content().map_err(refused)?;
        let store = &self.blobs.store;
        let whole = store.grown((start, kept), &file.upload).await;
        let to = (To::File(file.node.id), &whole.map_err(refused)?);
        self.write(file.person, to, terms).await
    }

    pub(crate) async fn forget_rewrites(&self) -> CapabilityResult<()> {
        forget(&self.access.db, unix_now()).await
    }
}
