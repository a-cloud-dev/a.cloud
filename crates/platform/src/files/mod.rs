mod access;
mod begun;
mod changes;
mod consent;
mod kinds;
mod kinds_feed;
mod kinds_read;
mod kinds_settle;
mod kinds_walk;
mod kinds_watch;
mod openers;
mod preview;
mod rewriting;
mod watch;
pub(crate) mod wire;
mod wire_kinds;
mod write;

use std::sync::Arc;

use acloud_base::{Ask, Cursor, Place};
use acloud_files::{Entry, Of, View, list};

use crate::{AppBlobs, CallBlobs, PluginBlob, Uploads};
use acloud_base::Error;
use acloud_base::secret::{random_token, unix_now};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

pub use access::FileAccess;
pub use consent::{FileGifts, FileGrant, GivenFile, Giving};
pub use kinds::{GivenReading, Reading, ReadingState, ReadingSwitch, drop_readings};
pub use kinds_feed::ChangePage;
pub use kinds_read::{Asking, Reader};
pub use openers::{DefaultFor, FileOpeners, OpenDefault, Whose, begin_key};
pub use preview::PreviewPainter;
pub use write::Keep;

const BORROW: &str = "INSERT INTO plugin_blobs
    (id, tenant, plugin_id, blob, name, media_type, size, created_at, is_borrowed)
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, true)";
const GIVEN: &str = "SELECT DISTINCT node_id FROM plugin_file_grants g
    JOIN nodes n ON n.id = g.node_id
    WHERE g.tenant = $1 AND g.plugin_id = $2 AND g.node_id > $3 AND (n.is_dir OR NOT $4)
    ORDER BY node_id LIMIT $5";

const MAX_PAGE: u16 = 200;
const MAX_BORROWED_PER_CALL: usize = 64;
const MAX_OPEN_SIZE: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginEntry {
    pub id: i64,
    pub is_folder: bool,
    pub name: String,
    pub media_type: String,
    pub size: u64,
    pub version: String,
    pub changed_at: i64,
    pub writable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePage {
    pub entries: Vec<PluginEntry>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderGrant {
    pub folder: PluginEntry,
    pub person: i64,
    pub since: i64,
}

impl PluginEntry {
    fn shown(entry: &Entry, writable: bool) -> Self {
        Self {
            id: entry.node.id,
            is_folder: entry.node.is_dir,
            name: entry.name.clone(),
            media_type: entry.node.mime.clone(),
            size: u64::try_from(entry.node.size).unwrap_or_default(),
            version: entry.node.etag.clone(),
            changed_at: entry.node.mtime,
            writable,
        }
    }
}

pub(crate) fn refused(error: Error) -> CapabilityError {
    match error {
        Error::NotFound | Error::ParentMissing => CapabilityError::NotFound,
        Error::Forbidden | Error::Unauthorized => CapabilityError::Denied,
        Error::Changed => CapabilityError::Conflict("the version changed".into()),
        Error::Locked => CapabilityError::Conflict("the file is locked".into()),
        Error::AlreadyExists(_) => CapabilityError::Conflict("the name is taken".into()),
        Error::Invalid { field, reason } => CapabilityError::Invalid(format!("{field}: {reason}")),
        Error::QuotaExceeded | Error::TeamFolderFull(_) | Error::Throttled | Error::Busy => {
            CapabilityError::Limit(error.to_string())
        }
        other => {
            tracing::error!(error = %other, "a file of a plugin cannot be handled");
            CapabilityError::Unavailable
        }
    }
}

fn page_size(asked: u32) -> u16 {
    u16::try_from(asked).unwrap_or(MAX_PAGE).clamp(1, MAX_PAGE)
}

fn node_of(id: &str) -> CapabilityResult<i64> {
    id.parse().map_err(|_| CapabilityError::NotFound)
}

#[derive(Clone)]
pub struct Drive {
    access: FileAccess,
    blobs: AppBlobs,
    uploads: Uploads,
    painter: Arc<dyn PreviewPainter>,
    turns: preview::Turns,
    rewrites: rewriting::Queue,
}

impl Drive {
    pub(crate) fn new(
        access: FileAccess,
        uploads: Uploads,
        painter: Arc<dyn PreviewPainter>,
    ) -> Self {
        Self {
            blobs: uploads.blobs().clone(),
            access,
            uploads,
            painter,
            turns: preview::Turns::default(),
            rewrites: rewriting::Queue::default(),
        }
    }

    pub async fn entry(&self, by: &Invocation, id: &str) -> CapabilityResult<PluginEntry> {
        let access = self.access.file_access(by, node_of(id)?).await?;
        Ok(PluginEntry::shown(&access.entry, access.is_writable()))
    }

    pub async fn children(
        &self,
        by: &Invocation,
        folder: Option<&str>,
        (after, limit): (Option<&str>, u32),
    ) -> CapabilityResult<FilePage> {
        let limit = page_size(limit);
        let Some(folder) = folder else {
            let page = (after, usize::from(limit));
            return self.given_entries(by, page).await;
        };
        let access = self.access.file_access(by, node_of(folder)?).await?;
        if !access.entry.node.is_dir {
            return Err(CapabilityError::Invalid("not a folder".into()));
        }
        let after = after.and_then(|after| after.split('\0').next());
        let ask = Ask {
            from: after.map_or(Place::Start, |after| Place::After(Cursor(after.to_owned()))),
            ..Ask::first(limit)
        };
        let (db, ctx) = self.access.as_person(access.viewer);
        let mut c = db.connection().await.map_err(refused)?;
        let of = Of::Folder(access.entry.node.id);
        let page = list(&mut c, &ctx, of, &View::default(), &ask)
            .await
            .map_err(refused)?;
        Ok(FilePage {
            entries: page
                .items
                .iter()
                .map(|entry| PluginEntry::shown(entry, access.writes(entry)))
                .collect(),
            next: page.next.map(|Cursor(next)| next),
        })
    }

    async fn given_entries(
        &self,
        by: &Invocation,
        page: (Option<&str>, usize),
    ) -> CapabilityResult<FilePage> {
        let (found, next) = self.given(by, page, false).await?;
        let entries = found.into_iter().map(|given| given.folder).collect();
        Ok(FilePage { entries, next })
    }

    pub async fn folders(
        &self,
        by: &Invocation,
        after: Option<&str>,
        limit: u32,
    ) -> CapabilityResult<(Vec<FolderGrant>, Option<String>)> {
        let limit = usize::from(page_size(limit));
        self.given(by, (after, limit), true).await
    }

    async fn given(
        &self,
        by: &Invocation,
        (after, limit): (Option<&str>, usize),
        only_folders: bool,
    ) -> CapabilityResult<(Vec<FolderGrant>, Option<String>)> {
        let after = after.map(node_of).transpose()?.unwrap_or_default();
        let mut after = after;
        let mut found: Vec<FolderGrant> = Vec::new();
        loop {
            let nodes: Vec<i64> = sqlx::query_scalar(GIVEN)
                .bind(&by.tenant)
                .bind(&by.plugin)
                .bind(after)
                .bind(only_folders)
                .bind(i64::try_from(limit + 1).unwrap_or(i64::MAX))
                .fetch_all(&self.access.db)
                .await?;
            let mut seen = self.access.file_access_each(by, &nodes).await?;
            for access in nodes.iter().filter_map(|node| seen.remove(node)) {
                if found.len() == limit {
                    let next = found.last().map(|last| last.folder.id.to_string());
                    return Ok((found, next));
                }
                found.push(FolderGrant {
                    folder: PluginEntry::shown(&access.entry, access.is_writable()),
                    person: access.grantor,
                    since: access.since,
                });
            }
            match nodes.last() {
                Some(&last) if nodes.len() > limit => after = last,
                _ => return Ok((found, None)),
            }
        }
    }

    pub async fn open(
        &self,
        by: &Invocation,
        id: &str,
        call: &mut CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        let access = self.access.file_access(by, node_of(id)?).await?;
        self.lend(by, access, call).await
    }

    async fn lend(
        &self,
        by: &Invocation,
        access: access::Access,
        call: &mut CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        let node = &access.entry.node;
        if node.is_dir {
            return Err(CapabilityError::Invalid("a folder has no content".into()));
        }
        let blob = node.content().map_err(refused)?;
        let size = u64::try_from(node.size).unwrap_or_default();
        if size > MAX_OPEN_SIZE {
            return Err(CapabilityError::Limit("a file opens up to 256 MiB".into()));
        }
        if call.borrowed() >= MAX_BORROWED_PER_CALL {
            return Err(CapabilityError::Limit("64 files in one call".into()));
        }
        let borrowed = random_token(32);
        sqlx::query(BORROW)
            .bind(&borrowed)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(blob)
            .bind(&access.entry.name)
            .bind(&node.mime)
            .bind(node.size)
            .bind(unix_now())
            .execute(&self.access.db)
            .await?;
        call.borrow(&borrowed);
        Ok(PluginBlob {
            id: borrowed,
            name: access.entry.name.clone(),
            media_type: node.mime.clone(),
            size,
        })
    }
}
