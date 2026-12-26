use std::time::Duration;

use acloud_base::Error;
use acloud_core::testing::aging;
use acloud_core::{Cloud, CloudConfig};
use acloud_files::blobs::{Blobs, Name, PART_BYTES, Remote, StoredBlob};
use acloud_files::uploads::{Space, Upload};
use acloud_s3::testing::{Flaw, config};
use bytes::Bytes;

use crate::s3_copies::{PART, Shelf, soon};

const PATIENCE: Duration = Duration::from_millis(500);
const HOLIDAY: Upload<'static> = Upload {
    person: 1,
    name: "holiday",
};

fn patterned(length: usize) -> Vec<u8> {
    (0_u32..).flat_map(u32::to_le_bytes).take(length).collect()
}

fn of(content: &[u8]) -> impl futures_util::Stream<Item = std::io::Result<Bytes>> + Send + use<> {
    let pieces: Vec<_> = content
        .chunks(7_000)
        .map(|piece| Ok(Bytes::copy_from_slice(piece)))
        .collect();
    futures_util::stream::iter(pieces)
}

async fn store(blobs: &Blobs, content: &[u8]) -> acloud_base::Result<StoredBlob> {
    Ok(blobs.store(of(content), None, ()).await?.0)
}

async fn cloud(shelf: &Shelf, part_bytes: u64) -> anyhow::Result<Cloud> {
    let config = CloudConfig {
        database_url: shelf.database.clone(),
        data: shelf.data.path().to_owned(),
        max_connections: 4,
        app_key: "a key only of the tests".to_owned(),
    };
    let remote = Remote {
        store: shelf.store.clone(),
        copy_bytes: 0,
        part_bytes,
    };
    Ok(Cloud::open_with(&config, Some(remote), None).await?)
}

#[tokio::test]
async fn a_large_file_arrives_in_parts_and_gets_its_name_inside_the_store() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let cloud = cloud(&shelf, PART).await?;
    let content = patterned(130_000);

    let stored = store(&cloud.blobs, &content).await?;

    let key = config(String::new()).object_key(Name::Blob(&stored.hash));
    assert_eq!(stored.hash, blake3::hash(&content).to_string());
    assert!(shelf.bucket.object(&key) == Some(content));
    assert_eq!(shelf.bucket.sizes(), [130_000]);
    assert_eq!((shelf.bucket.parts(), shelf.bucket.copied()), (3, 3));
    assert_eq!(shelf.bucket.largest_request() as u64, PART);
    assert!(shelf.bucket.unfinished().is_empty());
    assert!(aging::loose_pieces(&cloud.db).await?.is_empty());
    assert!(shelf.files()?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_file_of_exactly_one_part_is_not_sent_in_parts() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let cloud = cloud(&shelf, PART).await?;

    store(&cloud.blobs, &patterned(50_000)).await?;
    store(&cloud.blobs, &[]).await?;

    assert_eq!(shelf.bucket.parts(), 0);
    let mut sizes = shelf.bucket.sizes();
    sizes.sort_unstable();
    assert_eq!(sizes, [0, 50_000]);
    Ok(())
}

#[tokio::test]
async fn parts_grow_before_there_are_too_many() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let cloud = cloud(&shelf, 1).await?;

    store(&cloud.blobs, &patterned(2_504)).await?;

    let sent = (shelf.bucket.parts(), shelf.bucket.largest_request());
    assert_eq!(sent, (2_502, 2));
    assert_eq!(shelf.bucket.sizes(), [2_504]);
    Ok(())
}

#[tokio::test]
async fn a_broken_upload_is_not_stored_and_its_parts_are_removed() -> anyhow::Result<()> {
    for flaw in [
        Flaw::SecondPartFails,
        Flaw::CompletionFails,
        Flaw::EmptyCompletion,
        Flaw::SecondCopyFails,
        Flaw::ShortObjects,
        Flaw::ShortCopies,
    ] {
        let shelf = Shelf::new(flaw).await?;
        let cloud = cloud(&shelf, PART).await?;

        let stored = store(&cloud.blobs, &patterned(130_000)).await;

        assert!(matches!(stored, Err(Error::Storage { is_write: true })));
        assert!(shelf.bucket.parts() > 0);
        assert!(soon(|| Ok(shelf.bucket.unfinished().is_empty())).await?);
        aging::age_loose_pieces(&cloud.db).await?;
        aging::age_dead_blobs(&cloud.db).await?;
        cloud.blobs.sweep().await?;
        assert!(shelf.bucket.sizes().is_empty());
    }
    Ok(())
}

#[tokio::test]
async fn an_upload_the_person_left_leaves_nothing_behind() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::SecondPartHangs).await?;
    let cloud = cloud(&shelf, PART).await?;
    let content = patterned(130_000);

    let left = tokio::time::timeout(PATIENCE, store(&cloud.blobs, &content)).await;

    assert!(left.is_err());
    assert_eq!(shelf.bucket.parts(), 1);
    assert!(soon(|| Ok(shelf.bucket.unfinished().is_empty())).await?);
    assert!(shelf.files()?.is_empty());
    Ok(())
}

#[tokio::test]
async fn the_sweep_removes_a_lost_piece_and_keeps_one_of_an_open_upload() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let cloud = cloud(&shelf, PART_BYTES).await?;
    let uploads = &cloud.uploads;
    uploads.begin(HOLIDAY).await?;
    uploads
        .put_chunk(HOLIDAY, "1", of(&patterned(1_000)), Space::default())
        .await?;
    let endless =
        futures_util::StreamExt::chain(of(&patterned(2_000)), futures_util::stream::pending());
    let left = uploads.put_chunk(HOLIDAY, "2", endless, Space::default());
    assert!(tokio::time::timeout(PATIENCE, left).await.is_err());
    let [lost] = aging::loose_pieces(&cloud.db)
        .await?
        .try_into()
        .unwrap_or_default();
    let lost = config(String::new()).object_key(Name::Piece(&lost));
    shelf.bucket.place(&lost, patterned(3_000));
    shelf.bucket.begin(&lost, "2999-01-01T00:00:00.000Z");

    cloud.blobs.sweep().await?;
    assert_eq!(shelf.bucket.sizes().len(), 2);
    aging::age_loose_pieces(&cloud.db).await?;
    cloud.blobs.sweep().await?;

    assert_eq!(shelf.bucket.sizes(), [1_000]);
    assert!(shelf.bucket.unfinished().is_empty());
    assert!(aging::loose_pieces(&cloud.db).await?.is_empty());
    assert_eq!(
        uploads.assemble(HOLIDAY, Some(1_000), None).await?.size,
        1_000
    );
    uploads.abort(HOLIDAY).await?;
    assert_eq!(shelf.bucket.sizes(), [1_000]);
    Ok(())
}

#[tokio::test]
async fn a_piece_that_is_gone_from_the_store_is_no_shorter_file() -> anyhow::Result<()> {
    let shelf = Shelf::new(Flaw::Nothing).await?;
    let cloud = cloud(&shelf, PART_BYTES).await?;
    let uploads = &cloud.uploads;
    uploads.begin(HOLIDAY).await?;
    for chunk in ["1", "2"] {
        let content = of(&patterned(1_000));
        uploads
            .put_chunk(HOLIDAY, chunk, content, Space::default())
            .await?;
    }
    shelf.bucket.shorten(400);

    let assembled = uploads.assemble(HOLIDAY, None, None).await;

    assert!(matches!(assembled, Err(Error::Storage { .. })));
    assert_eq!(uploads.chunks(HOLIDAY).await?.len(), 2);
    Ok(())
}
