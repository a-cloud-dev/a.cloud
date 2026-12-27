use std::path::Path;

use acloud_base::{Db, Error, Result};
use acloud_files::blobs::{Blobs, PART_BYTES, Remote, StoredBlob};
use acloud_files::testing::FolderStore;
use bytes::Bytes;
use futures_util::TryStreamExt;
use sqlx::PgPool;

fn stores(db: &PgPool, data: &Path) -> Result<[Blobs; 2]> {
    let remote = Remote {
        store: FolderStore::open(&data.join("bucket"))? as _,
        copy_bytes: 0,
        part_bytes: PART_BYTES,
        parts_at_once: None,
    };
    Ok([
        Blobs::open(Db::new(db.clone()), &data.join("disk"), None)?,
        Blobs::open(Db::new(db.clone()), &data.join("remote"), Some(remote))?,
    ])
}

async fn store(blobs: &Blobs, content: Vec<u8>) -> Result<StoredBlob> {
    let body = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(content))]);
    Ok(blobs.store(body, None, ()).await?.0)
}

async fn content(blobs: &Blobs, stored: &StoredBlob) -> Result<Vec<u8>> {
    let parts: Vec<Bytes> = blobs
        .read(&stored.hash, 0..stored.size.unsigned_abs())
        .await?
        .try_collect()
        .await?;
    Ok(parts.concat())
}

#[sqlx::test]
async fn a_start_and_an_end_become_one_content_on_disk_and_in_remote_storage(
    db: PgPool,
) -> Result<()> {
    let data = tempfile::tempdir()?;
    let long: Vec<u8> = (0..3_000_000_u32).map(|at| at.to_le_bytes()[1]).collect();
    for blobs in stores(&db, data.path())? {
        let start = store(&blobs, long.clone()).await?;
        let end = store(&blobs, b"the end".to_vec()).await?;

        for kept in [0, 1, 2_999_999, long.len()] {
            let grown = blobs.grown((&start.hash, kept as u64), &end).await?;

            let whole = [&long[..kept], b"the end"].concat();
            assert_eq!(grown, store(&blobs, whole.clone()).await?);
            assert!(content(&blobs, &grown).await? == whole, "{kept} kept");
        }
    }
    Ok(())
}

#[sqlx::test]
async fn a_start_longer_than_its_content_never_becomes_a_file(db: PgPool) -> Result<()> {
    let data = tempfile::tempdir()?;
    for blobs in stores(&db, data.path())? {
        let start = store(&blobs, b"short".to_vec()).await?;
        let end = store(&blobs, b"!".to_vec()).await?;

        let refused = blobs.grown((&start.hash, 6), &end).await;

        assert!(matches!(refused, Err(Error::Invalid { .. })), "{refused:?}");
    }
    Ok(())
}
