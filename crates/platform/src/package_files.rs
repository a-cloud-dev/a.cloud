use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};
use acloud_runtime::Val;
use async_trait::async_trait;
use futures_util::TryStreamExt;

use crate::AppBlobs;
use crate::blobs::{MAX_READ, broken};
use crate::capability::{About, Answer, Capability, Turn, calls};
use crate::convert::{record, string};

const FIND: &str = "SELECT path, size, blob_hash FROM plugin_component_files
    WHERE (plugin_id, digest, path) = ($1, $2, $3)";
const LIST: &str = "SELECT path, size, blob_hash FROM plugin_component_files
    WHERE (plugin_id, digest) = ($1, $2) AND path > $3 ORDER BY path LIMIT $4";
const MAX_LISTED: u32 = 200;

#[derive(sqlx::FromRow)]
struct Found {
    path: String,
    size: i64,
    blob_hash: String,
}

impl Found {
    fn size(&self) -> u64 {
        u64::try_from(self.size).unwrap_or_default()
    }

    fn shown(self) -> Val {
        let size = self.size();
        record(vec![
            ("path", string(self.path)),
            ("size", Val::U64(size)),
            ("edition", string(self.blob_hash)),
        ])
    }
}

calls! { pub(crate) enum PackageFileCall {
    reading "list" => List { after: Option<String>, limit: u32 },
    reading "get" => Get { path: String },
    reading "read" => Read { path: String, edition: String, offset: u64, length: u32 },
} }

pub(crate) struct PackageFiles {
    pub(crate) blobs: AppBlobs,
}

#[async_trait]
impl Capability for PackageFiles {
    const ABOUT: About = About {
        name: "package-files",
        wit: include_str!("../wit/package-files.wit"),
    };
    type Call = PackageFileCall;

    async fn call(&self, turn: &mut Turn<'_>, call: PackageFileCall) -> Answer {
        let by = turn.call;
        match call {
            PackageFileCall::List { after, limit } => {
                let files = self.list(by, &after.unwrap_or_default(), limit).await?;
                Ok(Some(Val::List(
                    files.into_iter().map(Found::shown).collect(),
                )))
            }
            PackageFileCall::Get { path } => Ok(Some(self.find(by, &path).await?.shown())),
            PackageFileCall::Read {
                path,
                edition,
                offset,
                length,
            } => {
                let found = self.find(by, &path).await?;
                if found.blob_hash != edition {
                    return Err(CapabilityError::Conflict(
                        "another version of the app runs now, open the file again".into(),
                    ));
                }
                *turn.answered = Some(self.read(&found, offset, length).await?);
                Ok(None)
            }
        }
    }
}

impl PackageFiles {
    async fn find(&self, by: &Invocation, path: &str) -> CapabilityResult<Found> {
        sqlx::query_as(FIND)
            .bind(&by.plugin)
            .bind(&by.digest)
            .bind(path)
            .fetch_optional(&self.blobs.db)
            .await?
            .ok_or(CapabilityError::NotFound)
    }

    async fn list(&self, by: &Invocation, after: &str, limit: u32) -> CapabilityResult<Vec<Found>> {
        if !(1..=MAX_LISTED).contains(&limit) {
            return Err(CapabilityError::Limit(format!(
                "a page holds 1 to {MAX_LISTED} files"
            )));
        }
        Ok(sqlx::query_as(LIST)
            .bind(&by.plugin)
            .bind(&by.digest)
            .bind(after)
            .bind(i64::from(limit))
            .fetch_all(&self.blobs.db)
            .await?)
    }

    async fn read(&self, found: &Found, offset: u64, length: u32) -> CapabilityResult<Vec<u8>> {
        let left = found.size().saturating_sub(offset);
        let length = u64::from(length.min(MAX_READ)).min(left);
        if length == 0 {
            return Ok(Vec::new());
        }
        let range = offset..offset.saturating_add(length);
        let stream = self
            .blobs
            .store
            .read(&found.blob_hash, range)
            .await
            .map_err(broken)?;
        let chunks: Vec<_> = stream.try_collect().await.map_err(broken)?;
        Ok(chunks.concat())
    }
}
