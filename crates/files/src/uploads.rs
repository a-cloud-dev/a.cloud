use std::path::{Path, PathBuf};

use acloud_base::Result;
use bytes::Bytes;
use futures_util::Stream;

use crate::blobs::{Blobs, StoredBlob, StreamError};
use crate::unmoved;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub name: String,
    pub size: i64,
}

#[derive(Clone, Debug)]
pub struct Uploads {
    root: PathBuf,
    blobs: Blobs,
}

#[derive(Clone, Copy, Debug)]
pub struct Upload<'a> {
    pub person: i64,
    pub name: &'a str,
}

impl Uploads {
    pub fn open(root: &Path, blobs: Blobs) -> Result<Self> {
        std::fs::create_dir_all(root)?;
        Ok(Self {
            root: root.to_owned(),
            blobs,
        })
    }

    pub async fn begin(&self, upload: Upload<'_>) -> Result<()> {
        unmoved((&self.root, &self.blobs, upload))
    }

    pub async fn put_chunk<S, E>(
        &self,
        upload: Upload<'_>,
        chunk: &str,
        body: S,
        limit: Option<i64>,
    ) -> Result<()>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
    {
        unmoved((self, upload, chunk, body, limit))
    }

    pub async fn chunks(&self, upload: Upload<'_>) -> Result<Vec<Chunk>> {
        unmoved((self, upload))
    }

    pub async fn delete_chunk(&self, upload: Upload<'_>, chunk: &str) -> Result<()> {
        unmoved((self, upload, chunk))
    }

    pub async fn assemble(
        &self,
        upload: Upload<'_>,
        size: Option<i64>,
        limit: Option<i64>,
    ) -> Result<StoredBlob> {
        unmoved((self, upload, size, limit))
    }

    pub async fn abort(&self, upload: Upload<'_>) -> Result<()> {
        unmoved((self, upload))
    }

    pub async fn sweep(&self) -> Result<u64> {
        unmoved(self)
    }
}
