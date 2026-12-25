mod access;
mod changes;
mod consent;
mod covering;
mod openers;
mod preview;
mod watch;
mod write;

pub(super) use covering::{Asked, Cover, covers};

use super::{CallBlobs, Capabilities, CapabilityError, CapabilityResult, Invocation, PluginBlob};
use crate::files::{Entry, Files};
use crate::{Error, secret::random_token, secret::unix_now};

pub use consent::{FileGrant, GivenFile, Giving};
pub use openers::{DefaultFor, LiveOpener, OpenDefault};
pub use write::Keep;

const BORROW: &str = "INSERT INTO plugin_blobs
    (id, tenant, plugin_id, blob, name, media_type, size, created_at, is_borrowed)
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, true)";
const GIVEN: &str = "SELECT node_id FROM plugin_file_grants g
    JOIN nodes n ON n.id = g.node_id
    WHERE g.tenant = $1 AND g.plugin_id = $2 AND g.node_id > $3 AND (n.is_dir OR NOT $4)
    ORDER BY node_id";

const MAX_PAGE: u32 = 200;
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

pub(super) fn refused(error: Error) -> CapabilityError {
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

fn node_of(id: &str) -> CapabilityResult<i64> {
    id.parse().map_err(|_| CapabilityError::NotFound)
}

impl Capabilities {
    pub fn with_files(self, files: Files) -> Self {
        Self {
            files: Some(files),
            ..self
        }
    }

    fn files(&self) -> CapabilityResult<&Files> {
        self.files.as_ref().ok_or(CapabilityError::Unavailable)
    }

    pub async fn file_entry(
        &self,
        invocation: &Invocation,
        id: &str,
    ) -> CapabilityResult<PluginEntry> {
        let access = self.file_access(invocation, node_of(id)?).await?;
        Ok(PluginEntry::shown(&access.entry, access.is_writable()))
    }

    pub async fn file_children(
        &self,
        invocation: &Invocation,
        folder: Option<&str>,
        (after, limit): (Option<&str>, u32),
    ) -> CapabilityResult<FilePage> {
        let limit = limit.clamp(1, MAX_PAGE) as usize;
        let Some(folder) = folder else {
            return self.given_entries(invocation, (after, limit)).await;
        };
        let access = self.file_access(invocation, node_of(folder)?).await?;
        if !access.entry.node.is_dir {
            return Err(CapabilityError::Invalid("not a folder".into()));
        }
        let found = self
            .files()?
            .children(access.viewer, access.entry.node.id)
            .await
            .map_err(refused)?;
        let mut entries: Vec<PluginEntry> = found
            .iter()
            .filter(|entry| after.is_none_or(|after| entry.name.as_str() > after))
            .take(limit + 1)
            .map(|entry| PluginEntry::shown(entry, access.writes(entry)))
            .collect();
        let has_more = entries.len() > limit;
        entries.truncate(limit);
        let next = entries
            .last()
            .filter(|_| has_more)
            .map(|entry| entry.name.clone());
        Ok(FilePage { entries, next })
    }

    async fn given_entries(
        &self,
        invocation: &Invocation,
        page: (Option<&str>, usize),
    ) -> CapabilityResult<FilePage> {
        let (found, next) = self.given(invocation, page, false).await?;
        let entries = found.into_iter().map(|given| given.folder).collect();
        Ok(FilePage { entries, next })
    }

    pub async fn folder_grants(
        &self,
        invocation: &Invocation,
        after: Option<&str>,
        limit: u32,
    ) -> CapabilityResult<(Vec<FolderGrant>, Option<String>)> {
        let limit = limit.clamp(1, MAX_PAGE) as usize;
        self.given(invocation, (after, limit), true).await
    }

    async fn given(
        &self,
        invocation: &Invocation,
        (after, limit): (Option<&str>, usize),
        only_folders: bool,
    ) -> CapabilityResult<(Vec<FolderGrant>, Option<String>)> {
        let after = after.map(node_of).transpose()?.unwrap_or_default();
        let rows: Vec<i64> = sqlx::query_scalar(GIVEN)
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(after)
            .bind(only_folders)
            .fetch_all(&self.db)
            .await?;
        let mut found: Vec<FolderGrant> = Vec::new();
        for node in rows {
            if found.last().is_some_and(|last| last.folder.id == node) {
                continue;
            }
            let access = match self.file_access(invocation, node).await {
                Ok(access) => access,
                Err(CapabilityError::NotFound) => continue,
                Err(error) => return Err(error),
            };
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
        Ok((found, None))
    }

    pub async fn open_file(
        &self,
        invocation: &Invocation,
        id: &str,
        call: &mut CallBlobs,
    ) -> CapabilityResult<PluginBlob> {
        let access = self.file_access(invocation, node_of(id)?).await?;
        let node = &access.entry.node;
        let blob = node
            .blob
            .as_deref()
            .ok_or_else(|| CapabilityError::Invalid("a folder has no content".into()))?;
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
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(blob)
            .bind(&access.entry.name)
            .bind(&node.mime)
            .bind(node.size)
            .bind(unix_now())
            .execute(&self.db)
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
