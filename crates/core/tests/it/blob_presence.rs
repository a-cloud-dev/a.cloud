use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use acloud_base::{Db, Error, Result};
use acloud_files::blobs::{Blobs, PART_BYTES, Presence, Remote, StoredBlob};
use acloud_files::testing::FolderStore;
use bytes::Bytes;
use sqlx::PgPool;

async fn stored(blobs: &Blobs) -> Result<StoredBlob> {
    let body = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("a package"))]);
    Ok(blobs.store(body, None, ()).await?.0)
}

fn file(root: &Path, hash: &str) -> PathBuf {
    let folder = root.join("blobs").join(&hash[..2]).join(&hash[2..4]);
    folder.join(hash)
}

#[sqlx::test]
async fn a_file_in_the_store_is_whole_damaged_or_gone(db: PgPool) -> Result<()> {
    let root = tempfile::tempdir()?;
    let blobs = Blobs::open(Db::new(db), root.path(), None)?;
    let hash = stored(&blobs).await?.hash;
    let whole = blobs.presence(&hash).await;
    assert!(matches!(whole, Presence::File { size: 9, .. }), "{whole:?}");
    assert!(blobs.is_intact(&hash).await?);

    fs::write(file(root.path(), &hash), "a pack")?;
    assert_ne!(blobs.presence(&hash).await, whole);
    assert!(!blobs.is_intact(&hash).await?);

    fs::remove_file(file(root.path(), &hash))?;
    assert_eq!(blobs.presence(&hash).await, Presence::Absent);
    assert!(matches!(blobs.is_intact(&hash).await, Err(Error::NotFound)));
    Ok(())
}

#[sqlx::test]
async fn an_object_in_remote_storage_is_there_or_gone_and_an_outage_is_neither(
    db: PgPool,
) -> Result<()> {
    let root = tempfile::tempdir()?;
    let bucket = root.path().join("bucket");
    let remote = Remote {
        store: FolderStore::open(&bucket)? as Arc<_>,
        copy_bytes: u64::MAX,
        part_bytes: PART_BYTES,
        parts_at_once: None,
    };
    let blobs = Blobs::open(Db::new(db), &root.path().join("server"), Some(remote))?;
    let hash = stored(&blobs).await?.hash;
    assert_eq!(blobs.presence(&hash).await, Presence::Remote);

    fs::remove_file(bucket.join(&hash))?;
    assert_eq!(blobs.presence(&hash).await, Presence::Absent);

    fs::remove_dir_all(&bucket)?;
    fs::write(&bucket, "not a folder")?;
    assert_eq!(blobs.presence(&hash).await, Presence::Unknown);
    Ok(())
}
