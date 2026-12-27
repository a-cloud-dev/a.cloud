use std::fs::File;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use acloud_base::{Db, Result};
use acloud_files::blobs::{Backend, BlobStream, Blobs, BoxFuture, Remote, RemoteBlobs};
use acloud_files::testing::FolderStore;
use bytes::Bytes;
use sqlx::PgPool;

const HOUR: Duration = Duration::from_secs(60 * 60);
const CLAIM_EVERY: Duration = Duration::from_millis(50);
const SLOW: Duration = Duration::from_secs(1);

fn age(file: &Path, by: Duration) -> Result<()> {
    let file = File::options().write(true).open(file)?;
    Ok(file.set_modified(SystemTime::now() - by)?)
}

#[derive(Debug)]
struct DaysLongStore {
    folder: Arc<FolderStore>,
    beside: Blobs,
}

impl RemoteBlobs for DaysLongStore {
    fn backend(&self) -> Backend {
        self.folder.backend()
    }

    fn put<'a>(&'a self, hash: &'a str, file: &'a Path) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            age(file, 25 * HOUR)?;
            tokio::time::sleep(SLOW).await;
            self.beside.sweep().await?;
            self.folder.put(hash, file).await
        })
    }

    fn read<'a>(&'a self, hash: &'a str, range: Range<u64>) -> BoxFuture<'a, Result<BlobStream>> {
        self.folder.read(hash, range)
    }

    fn fetch<'a>(&'a self, hash: &'a str) -> BoxFuture<'a, Result<(u64, BlobStream)>> {
        self.folder.fetch(hash)
    }

    fn delete<'a>(&'a self, hash: &'a str) -> BoxFuture<'a, Result<()>> {
        self.folder.delete(hash)
    }

    fn abort_leftovers(&self, older_than: Duration) -> BoxFuture<'_, Result<u64>> {
        self.folder.abort_leftovers(older_than)
    }
}

#[sqlx::test]
async fn the_sweep_removes_what_a_stopped_server_left_in_staging_after_a_day(
    db: PgPool,
) -> Result<()> {
    let data = tempfile::tempdir()?;
    let blobs = Blobs::open(Db::new(db), data.path(), None)?;
    let [left, recent] = ["left", "recent"].map(|name| blobs.staging_directory().join(name));
    for file in [&left, &recent] {
        std::fs::write(file, "half a file")?;
    }
    age(&left, 25 * HOUR)?;
    age(&recent, 23 * HOUR)?;

    blobs.sweep().await?;

    assert!(!left.exists());
    assert!(recent.exists());
    Ok(())
}

#[sqlx::test]
async fn a_file_on_its_way_to_remote_storage_for_more_than_a_day_outlives_the_sweep(
    db: PgPool,
) -> Result<()> {
    let data = tempfile::tempdir()?;
    let store = DaysLongStore {
        folder: FolderStore::open(&data.path().join("bucket"))?,
        beside: Blobs::open(Db::new(db.clone()), data.path(), None)?,
    };
    let remote = Remote {
        store: Arc::new(store),
        copy_bytes: u64::MAX,
    };
    let blobs = Blobs::open(Db::new(db), data.path(), Some(remote))?.claiming_every(CLAIM_EVERY);
    let body = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("long"))]);

    let (stored, ()) = blobs.store(body, None, ()).await?;

    assert!(data.path().join("bucket").join(&stored.hash).exists());
    Ok(())
}
