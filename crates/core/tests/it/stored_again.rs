use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use acloud_base::{Db, Error, Result};
use acloud_core::testing::aging;
use acloud_files::blobs::{
    Backend, BlobStream, Blobs, BoxFuture, Name, PART_BYTES, PARTS_AT_ONCE, Parts, Remote,
    RemoteBlobs, StoredBlob,
};
use acloud_files::testing::FolderStore;
use bytes::Bytes;
use sqlx::PgPool;

const CLAIM_EVERY: Duration = Duration::from_millis(50);
const SLOW: Duration = Duration::from_secs(1);

#[derive(Debug)]
struct SlowStore {
    folder: Arc<FolderStore>,
    swept_by: Option<Blobs>,
    db: PgPool,
}

impl RemoteBlobs for SlowStore {
    fn backend(&self) -> Backend {
        self.folder.backend()
    }

    fn put<'a>(&'a self, name: Name<'a>, file: &'a Path) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            self.folder.put(name, file).await?;
            if let Some(other) = &self.swept_by {
                aging::age_dead_blobs(&self.db).await?;
                tokio::time::sleep(SLOW).await;
                other.sweep().await?;
            }
            Ok(())
        })
    }

    fn begin<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<Box<dyn Parts>>> {
        self.folder.begin(name)
    }

    fn copy<'a>(&'a self, from: Name<'a>, to: Name<'a>, size: u64) -> BoxFuture<'a, Result<()>> {
        self.folder.copy(from, to, size)
    }

    fn read<'a>(&'a self, name: Name<'a>, range: Range<u64>) -> BoxFuture<'a, Result<BlobStream>> {
        self.folder.read(name, range)
    }

    fn fetch<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<(u64, BlobStream)>> {
        self.folder.fetch(name)
    }

    fn delete<'a>(&'a self, name: Name<'a>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            tokio::time::sleep(SLOW).await;
            self.folder.delete(name).await
        })
    }

    fn abort_leftovers(&self, older_than: Duration) -> BoxFuture<'_, Result<u64>> {
        self.folder.abort_leftovers(older_than)
    }
}

struct Shelf {
    data: tempfile::TempDir,
    folder: Arc<FolderStore>,
    db: PgPool,
}

impl Shelf {
    fn new(db: PgPool) -> Result<Self> {
        let data = tempfile::tempdir()?;
        let folder = FolderStore::open(&data.path().join("bucket"))?;
        Ok(Self { data, folder, db })
    }

    fn server(&self, name: &str, swept_by: Option<Blobs>) -> Result<Blobs> {
        let store = SlowStore {
            folder: self.folder.clone(),
            swept_by,
            db: self.db.clone(),
        };
        let root = self.data.path().join(name);
        let remote = Remote {
            store: Arc::new(store),
            copy_bytes: u64::MAX,
            part_bytes: PART_BYTES,
            parts_at_once: PARTS_AT_ONCE,
        };
        Blobs::open(Db::new(self.db.clone()), &root, Some(remote))
    }

    fn object(&self, stored: &StoredBlob) -> PathBuf {
        self.data.path().join("bucket").join(&stored.hash)
    }
}

async fn store(blobs: &Blobs) -> Result<StoredBlob> {
    let body = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("again"))]);
    let (stored, ()) = blobs.store(body, None, ()).await?;
    Ok(stored)
}

#[sqlx::test]
async fn a_file_uploaded_again_while_the_sweep_removes_it_from_remote_storage_stays(
    db: PgPool,
) -> Result<()> {
    let shelf = Shelf::new(db)?;
    let blobs = shelf.server("one", None)?;
    let first = store(&blobs).await?;
    aging::age_dead_blobs(&shelf.db).await?;
    let sweeper = {
        let other = shelf.server("two", None)?;
        tokio::spawn(async move { other.sweep().await })
    };
    tokio::time::sleep(SLOW / 2).await;

    let again = store(&blobs).await?;

    assert_eq!(sweeper.await.map_err(|_| Error::WorkerStopped)??, 1);
    assert_eq!(first, again);
    assert!(shelf.object(&again).exists());
    Ok(())
}

#[sqlx::test]
async fn an_upload_to_remote_storage_longer_than_the_grace_time_survives_the_sweep(
    db: PgPool,
) -> Result<()> {
    let shelf = Shelf::new(db)?;
    let other = shelf.server("two", None)?;
    let blobs = shelf
        .server("one", Some(other))?
        .claiming_every(CLAIM_EVERY);

    let stored = store(&blobs).await?;

    assert!(shelf.object(&stored).exists());
    Ok(())
}
