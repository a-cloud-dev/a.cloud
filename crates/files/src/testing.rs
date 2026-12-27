mod sample;

pub use sample::sample;

use std::io::ErrorKind;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use acloud_base::{Error, Result};
use bytes::Bytes;
use tokio::fs;

use crate::blobs::{Backend, BlobStream, BoxFuture, Name, Parts, RemoteBlobs};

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

impl FolderStore {
    fn path(&self, name: Name<'_>) -> PathBuf {
        let (Name::Blob(name) | Name::Piece(name)) = name;
        self.folder.join(name)
    }
}

struct FolderParts {
    target: PathBuf,
    parts: Vec<u8>,
}

impl Parts for FolderParts {
    fn send<'a>(&'a mut self, file: &'a Path) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            self.parts.extend(fs::read(file).await?);
            Ok(())
        })
    }

    fn finish(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move { Ok(fs::write(&self.target, &self.parts).await?) })
    }
}

impl RemoteBlobs for FolderStore {
    fn backend(&self) -> Backend {
        Backend::S3
    }

    fn put<'a>(&'a self, name: Name<'a>, file: &'a Path) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            fs::copy(file, self.path(name)).await?;
            Ok(())
        })
    }

    fn begin<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<Box<dyn Parts>>> {
        let parts = FolderParts {
            target: self.path(name),
            parts: Vec::new(),
        };
        Box::pin(async move { Ok(Box::new(parts) as Box<dyn Parts>) })
    }

    fn copy<'a>(&'a self, from: Name<'a>, to: Name<'a>, _: u64) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            fs::copy(self.path(from), self.path(to)).await?;
            Ok(())
        })
    }

    fn read<'a>(&'a self, name: Name<'a>, range: Range<u64>) -> BoxFuture<'a, Result<BlobStream>> {
        Box::pin(async move {
            let bytes = match fs::read(self.path(name)).await {
                Err(error) if error.kind() == ErrorKind::NotFound => return Err(Error::NotFound),
                bytes => bytes?,
            };
            let start = usize::try_from(range.start).map_err(|_| Error::NotFound)?;
            let end = usize::try_from(range.end).map_or(bytes.len(), |end| end.min(bytes.len()));
            let part = Bytes::copy_from_slice(bytes.get(start..end).ok_or(Error::NotFound)?);
            let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(part)]);
            Ok(Box::pin(stream) as BlobStream)
        })
    }

    fn fetch<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<(u64, BlobStream)>> {
        Box::pin(async move {
            let size = fs::metadata(self.path(name)).await?.len();
            Ok((size, self.read(name, 0..size).await?))
        })
    }

    fn delete<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            fs::remove_file(self.path(name)).await?;
            Ok(())
        })
    }

    fn abort_leftovers(&self, _: Duration) -> BoxFuture<'_, Result<u64>> {
        Box::pin(async { Ok(0) })
    }
}
