use std::fmt::Debug;
use std::future::Future;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use acloud_base::{Db, Result};
use bytes::Bytes;
use futures_util::Stream;
use tokio::fs::File;

use crate::unmoved;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub type BlobStream = Pin<Box<dyn Stream<Item = std::io::Result<Bytes>> + Send>>;
pub type StreamError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredBlob {
    pub hash: String,
    pub size: i64,
}

pub trait Tap: Send + 'static {
    fn update(&mut self, bytes: &[u8]);
}

impl Tap for () {
    fn update(&mut self, _: &[u8]) {}
}

pub trait RemoteBlobs: Send + Sync + Debug {
    fn name(&self) -> &'static str;
    fn put<'a>(&'a self, hash: &'a str, file: &'a Path) -> BoxFuture<'a, Result<()>>;
    fn read<'a>(&'a self, hash: &'a str, range: Range<u64>) -> BoxFuture<'a, Result<BlobStream>>;
    fn fetch<'a>(&'a self, hash: &'a str, to: &'a Path) -> BoxFuture<'a, Result<()>>;
    fn delete<'a>(&'a self, hash: &'a str) -> BoxFuture<'a, Result<()>>;
}

#[derive(Clone, Debug)]
pub struct Blobs {
    db: Db,
    root: PathBuf,
    remote: Option<Arc<dyn RemoteBlobs>>,
}

impl Blobs {
    pub fn open(db: Db, root: &Path, remote: Option<Arc<dyn RemoteBlobs>>) -> Result<Self> {
        std::fs::create_dir_all(root.join("blobs"))?;
        std::fs::create_dir_all(root.join("staging"))?;
        Ok(Self {
            db,
            root: root.to_owned(),
            remote,
        })
    }

    pub async fn store<S, E, T>(
        &self,
        body: S,
        limit: Option<i64>,
        tap: T,
    ) -> Result<(StoredBlob, T)>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
        T: Tap,
    {
        unmoved((&self.db, &self.root, &self.remote, body, limit, tap))
    }

    pub async fn read(&self, hash: &str, range: Range<u64>) -> Result<BlobStream> {
        unmoved((self, hash, range))
    }

    pub async fn file(&self, hash: &str) -> Result<File> {
        unmoved((self, hash))
    }

    pub async fn sweep(&self) -> Result<u64> {
        unmoved(self)
    }
}
