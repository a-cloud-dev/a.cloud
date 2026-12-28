use std::io::Write;
use std::ops::Range;
use std::time::Duration;

use acloud_base::Error;
use acloud_files::blobs::{Name, RemoteBlobs};
use acloud_s3::testing::real::RealStore;
use acloud_s3::{S3BlobStore, S3Config, S3Limits};
use bytes::Bytes;
use futures_util::TryStreamExt;
use tempfile::NamedTempFile;

use super::front::losing_one_answer;

const HASH: &str = "0123456789012345678901234567890123456789012345678901234567890123";
const BLOB: Name<'static> = Name::Blob(HASH);
const PIECE: Name<'static> = Name::Piece("holiday");
const PART: usize = 5 * 1024 * 1024;
const LAST: usize = 1_234;

fn store(settings: &S3Config) -> anyhow::Result<S3BlobStore> {
    let limits = S3Limits {
        copy_part_bytes: PART as u64,
        ..S3Limits::default()
    };
    Ok(S3BlobStore::new(settings.clone(), limits)?)
}

fn patterned(length: usize) -> Vec<u8> {
    (0_u64..)
        .flat_map(|number| number.wrapping_mul(0x9E37_79B9_7F4A_7C15).to_le_bytes())
        .take(length)
        .collect()
}

fn file_of(content: &[u8]) -> anyhow::Result<NamedTempFile> {
    let mut file = NamedTempFile::new()?;
    file.write_all(content)?;
    Ok(file)
}

async fn whole(store: &S3BlobStore, name: Name<'_>) -> anyhow::Result<(u64, Vec<u8>)> {
    let (size, parts) = store.fetch(name).await?;
    let parts: Vec<Bytes> = parts.try_collect().await?;
    Ok((size, parts.concat()))
}

async fn part(store: &S3BlobStore, range: Range<u64>) -> anyhow::Result<Vec<u8>> {
    let parts: Vec<Bytes> = store.read(BLOB, range).await?.try_collect().await?;
    Ok(parts.concat())
}

async fn send_in_parts(store: &S3BlobStore, name: Name<'_>, content: &[u8]) -> anyhow::Result<()> {
    let mut parts = store.begin(name).await?;
    for piece in content.chunks(PART) {
        parts.send(file_of(piece)?.path()).await?;
    }
    Ok(parts.finish().await?)
}

async fn within_time(real: &RealStore, unfinished: usize) -> anyhow::Result<bool> {
    for _ in 0..50 {
        if real.unfinished().await? == unfinished {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Ok(false)
}

async fn assert_whole_and_in_ranges(real: &RealStore, settings: &S3Config) -> anyhow::Result<()> {
    let content = patterned(3 * 1024 * 1024 + 1);
    let size = content.len();
    let store = store(settings)?;

    store.put(BLOB, file_of(&content)?.path()).await?;

    assert!(whole(&store, BLOB).await? == (size as u64, content.clone()));
    for range in [
        0..1,
        0..size,
        size - 1..size,
        size - 5..size + 100,
        70_000..200_000,
    ] {
        let expected = &content[range.start..range.end.min(size)];
        let asked = range.start as u64..range.end as u64;
        assert!(part(&store, asked).await? == expected, "{range:?}");
    }
    let behind = size as u64..size as u64 + 10;
    assert!(part(&store, behind).await?.is_empty());
    store.delete(BLOB).await?;
    assert!(real.objects().await?.is_empty());
    Ok(())
}

#[tokio::test]
#[ignore = "needs a real S3 server, see docs/services.md"]
async fn a_file_comes_back_whole_and_in_ranges() -> anyhow::Result<()> {
    let real = RealStore::from_environment("ranges")?;
    assert_whole_and_in_ranges(&real, &real.config).await
}

#[tokio::test]
#[ignore = "needs a real S3 server with the bucket in its host name, see docs/services.md"]
async fn a_bucket_in_the_host_name_serves_the_same() -> anyhow::Result<()> {
    let real = RealStore::from_environment("host")?;
    let mut settings = real.config.clone();
    settings.force_path_style = false;
    assert_whole_and_in_ranges(&real, &settings).await
}

#[tokio::test]
#[ignore = "needs a real S3 server, see docs/services.md"]
async fn an_empty_file_is_a_file() -> anyhow::Result<()> {
    let real = RealStore::from_environment("empty")?;
    let store = store(&real.config)?;

    store.put(BLOB, file_of(b"")?.path()).await?;

    assert_eq!(whole(&store, BLOB).await?, (0, Vec::new()));
    assert!(part(&store, 0..10).await?.is_empty());
    Ok(store.delete(BLOB).await?)
}

#[tokio::test]
#[ignore = "needs a real S3 server, see docs/services.md"]
async fn many_parts_become_one_file_and_are_copied_in_parts() -> anyhow::Result<()> {
    let real = RealStore::from_environment("parts")?;
    let store = store(&real.config)?;
    let content = patterned(12 * PART + LAST);

    send_in_parts(&store, PIECE, &content).await?;
    store.copy(PIECE, BLOB, content.len() as u64).await?;
    store.delete(PIECE).await?;

    assert!(whole(&store, BLOB).await?.1 == content);
    assert_eq!(real.objects().await?, [real.config.object_key(BLOB)]);
    assert_eq!(real.unfinished().await?, 0);
    Ok(store.delete(BLOB).await?)
}

#[tokio::test]
#[ignore = "needs a real S3 server, see docs/services.md"]
async fn a_part_and_a_completion_without_an_answer_do_no_harm() -> anyhow::Result<()> {
    let real = RealStore::from_environment("lost answers")?;
    let content = patterned(2 * PART + LAST);
    for marker in ["partNumber=2", "CompleteMultipartUpload"] {
        let (endpoint, loss) = losing_one_answer(&real.config.endpoint, marker).await?;
        let mut settings = real.config.clone();
        settings.endpoint = endpoint;
        let store = store(&settings)?;

        send_in_parts(&store, BLOB, &content).await?;

        assert!(loss.happened(), "{marker}");
        assert!(whole(&store, BLOB).await?.1 == content, "{marker}");
        assert!(within_time(&real, 0).await?);
        store.delete(BLOB).await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "needs a real S3 server, see docs/services.md"]
async fn unfinished_uploads_go_when_left_abandoned_or_old() -> anyhow::Result<()> {
    let real = RealStore::from_environment("unfinished")?;
    let store = store(&real.config)?;
    let file = file_of(&patterned(PART))?;

    let mut left = store.begin(PIECE).await?;
    left.send(file.path()).await?;
    assert_eq!(real.unfinished().await?, 1);
    drop(left);
    assert!(within_time(&real, 0).await?);

    for _ in 0..3 {
        let mut lost = store.begin(PIECE).await?;
        lost.send(file.path()).await?;
        std::mem::forget(lost);
    }
    assert_eq!(store.abort_leftovers(Duration::from_secs(3600)).await?, 0);
    assert_eq!(real.unfinished().await?, 3);
    store.abandon(PIECE).await?;
    assert_eq!(real.unfinished().await?, 0);

    std::mem::forget(store.begin(BLOB).await?);
    tokio::time::sleep(Duration::from_millis(1_100)).await;
    assert_eq!(store.abort_leftovers(Duration::ZERO).await?, 1);
    assert_eq!(real.unfinished().await?, 0);
    assert!(real.objects().await?.is_empty());
    Ok(())
}

#[tokio::test]
#[ignore = "needs a real S3 server, see docs/services.md"]
async fn what_is_missing_is_not_found_and_can_be_deleted() -> anyhow::Result<()> {
    let real = RealStore::from_environment("missing")?;
    let store = store(&real.config)?;

    store.delete(BLOB).await?;
    store.abandon(PIECE).await?;

    assert!(matches!(store.fetch(BLOB).await, Err(Error::NotFound)));
    assert!(matches!(store.read(BLOB, 0..1).await, Err(Error::NotFound)));
    Ok(())
}

#[tokio::test]
#[ignore = "needs a real S3 server, see docs/services.md"]
async fn a_wrong_key_or_bucket_is_a_failure_and_not_a_missing_file() -> anyhow::Result<()> {
    let real = RealStore::from_environment("wrong")?;
    let changes: [fn(&mut S3Config); 3] = [
        |settings| settings.secret_key = "0".repeat(settings.secret_key.len()),
        |settings| settings.access_key = "GK000000000000000000000000".to_owned(),
        |settings| settings.bucket = "there-is-no-such-bucket".to_owned(),
    ];
    for (index, change) in changes.into_iter().enumerate() {
        let mut settings = real.config.clone();
        change(&mut settings);
        let store = store(&settings)?;
        let put = store.put(BLOB, file_of(b"a")?.path()).await;
        let begun = store.begin(BLOB).await.map(drop);
        let deleted = store.delete(BLOB).await;
        for write in [put, begun, deleted] {
            assert!(
                matches!(write, Err(Error::Storage { is_write: true })),
                "{index}: {write:?}"
            );
        }
        let read = store.fetch(BLOB).await.map(drop);
        assert!(
            matches!(read, Err(Error::Storage { is_write: false })),
            "{index}: {read:?}"
        );
    }
    Ok(())
}
