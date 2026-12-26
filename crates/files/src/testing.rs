mod sample;

pub use sample::sample;

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use acloud_base::{Error, Result};
use bytes::Bytes;
use tokio::fs;

use crate::blobs::{Backend, BlobStream, BoxFuture, RemoteBlobs};

#[derive(Debug)]
pub struct FolderStore {
    folder: PathBuf,
}

impl FolderStore {
    pub fn open(folder: &Path) -> Result<Arc<Self>> {
        std::fs::create_dir_all(folder)?;
        Ok(Arc::new(Self {
            folder: folder.to_owned(),
        }))
    }
}

impl RemoteBlobs for FolderStore {
    fn backend(&self) -> Backend {
        Backend::S3
    }

    fn put<'a>(&'a self, hash: &'a str, file: &'a Path) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            fs::copy(file, self.folder.join(hash)).await?;
            Ok(())
        })
    }

    fn read<'a>(&'a self, hash: &'a str, range: Range<u64>) -> BoxFuture<'a, Result<BlobStream>> {
        Box::pin(async move {
            let bytes = fs::read(self.folder.join(hash)).await?;
            let start = usize::try_from(range.start).map_err(|_| Error::NotFound)?;
            let end = usize::try_from(range.end).map_or(bytes.len(), |end| end.min(bytes.len()));
            let part = Bytes::copy_from_slice(bytes.get(start..end).ok_or(Error::NotFound)?);
            let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(part)]);
            Ok(Box::pin(stream) as BlobStream)
        })
    }

    fn fetch<'a>(&'a self, hash: &'a str) -> BoxFuture<'a, Result<(u64, BlobStream)>> {
        Box::pin(async move {
            let size = fs::metadata(self.folder.join(hash)).await?.len();
            Ok((size, self.read(hash, 0..size).await?))
        })
    }

    fn delete<'a>(&'a self, hash: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            fs::remove_file(self.folder.join(hash)).await?;
            Ok(())
        })
    }

    fn abort_leftovers(&self, _: Duration) -> BoxFuture<'_, Result<u64>> {
        Box::pin(async { Ok(0) })
    }
}
