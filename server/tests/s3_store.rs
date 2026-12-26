use std::io::Write;
use std::time::Duration;

use acloud_base::Error;
use acloud_files::blobs::RemoteBlobs;
use app::services::s3::{S3BlobStore, S3Config, S3Limits};
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::{StreamExt, TryStreamExt};

use crate::s3_bucket::{self, Bucket, Flaw};

const HASH: &str = "0123456789012345678901234567890123456789012345678901234567890123";
const IDLE: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(30);
const PART: usize = 512 * 1024;

#[derive(Clone, Copy)]
enum Manner {
    Slow,
    Silent,
    Refusing,
    Page,
    LongList,
}

async fn take(manner: Manner, request: Request) -> Response {
    let is_read = request.method() == Method::GET;
    match manner {
        Manner::Page => "please sign in".into_response(),
        Manner::LongList => {
            let filler = " ".repeat(3 * 1024 * 1024);
            format!("<Result>{filler}<IsTruncated>false</IsTruncated></Result>").into_response()
        }
        Manner::Refusing => StatusCode::FORBIDDEN.into_response(),
        Manner::Silent if is_read => {
            let first = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("a"))]);
            let body = Body::from_stream(first.chain(futures_util::stream::pending()));
            ([("content-length", "2")], body).into_response()
        }
        Manner::Silent => {
            let _unread = request;
            std::future::pending().await
        }
        Manner::Slow if is_read => {
            let parts = futures_util::stream::iter(0..12).then(|_| async {
                tokio::time::sleep(Duration::from_millis(250)).await;
                Ok::<_, std::io::Error>(Bytes::from("x"))
            });
            ([("content-length", "12")], Body::from_stream(parts)).into_response()
        }
        Manner::Slow => {
            let mut body = request.into_body().into_data_stream();
            let mut taken = 0;
            while let Some(Ok(part)) = body.next().await {
                taken += part.len();
                if taken >= PART {
                    taken = 0;
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
            [("etag", "\"taken\"")].into_response()
        }
    }
}

async fn serve(manner: Manner) -> anyhow::Result<S3BlobStore> {
    let router = Router::new().fallback(move |request| take(manner, request));
    store_at(s3_bucket::serve(router).await?, u64::MAX)
}

pub fn config(endpoint: String) -> S3Config {
    S3Config {
        endpoint,
        bucket: s3_bucket::NAME.to_owned(),
        region: s3_bucket::REGION.to_owned(),
        prefix: "cloud one".to_owned(),
        access_key: s3_bucket::ACCESS_KEY.to_owned(),
        secret_key: s3_bucket::SECRET_KEY.to_owned(),
        force_path_style: true,
    }
}

fn object_key() -> String {
    config(String::new()).object_key(HASH)
}

fn store_at(endpoint: String, part_bytes: u64) -> anyhow::Result<S3BlobStore> {
    let limits = S3Limits {
        connect: IDLE,
        idle: IDLE,
        part_bytes,
    };
    Ok(S3BlobStore::new(config(endpoint), limits)?)
}

fn file_of(megabytes: u64) -> std::io::Result<tempfile::NamedTempFile> {
    let file = tempfile::NamedTempFile::new()?;
    file.as_file().set_len(megabytes * 1024 * 1024)?;
    Ok(file)
}

fn patterned(length: usize) -> std::io::Result<tempfile::NamedTempFile> {
    let mut file = tempfile::NamedTempFile::new()?;
    let bytes: Vec<u8> = (0_u32..).flat_map(u32::to_le_bytes).take(length).collect();
    file.write_all(&bytes)?;
    Ok(file)
}

#[tokio::test]
async fn an_upload_that_takes_longer_than_the_idle_time_stays_alive() -> anyhow::Result<()> {
    let store = serve(Manner::Slow).await?;
    let file = file_of(24)?;

    store.put(HASH, file.path()).await?;

    assert_eq!(store.sent_bytes(), 24 * 1024 * 1024);
    Ok(())
}

#[tokio::test]
async fn a_download_that_takes_longer_than_the_idle_time_stays_alive() -> anyhow::Result<()> {
    let store = serve(Manner::Slow).await?;

    let (size, parts) = store.fetch(HASH).await?;

    let parts: Vec<Bytes> = parts.try_collect().await?;
    assert_eq!((size, parts.concat()), (12, b"xxxxxxxxxxxx".to_vec()));
    Ok(())
}

#[tokio::test]
async fn a_store_that_falls_silent_ends_an_upload_that_was_not_read_into_memory()
-> anyhow::Result<()> {
    let store = serve(Manner::Silent).await?;
    let file = file_of(256)?;

    let put = tokio::time::timeout(PATIENCE, store.put(HASH, file.path())).await?;

    assert!(matches!(put, Err(Error::Storage { is_write: true })));
    assert!(store.sent_bytes() < 64 * 1024 * 1024);
    Ok(())
}

#[tokio::test]
async fn a_store_that_falls_silent_ends_a_download() -> anyhow::Result<()> {
    let store = serve(Manner::Silent).await?;
    let (_, parts) = store.fetch(HASH).await?;

    let fetched = tokio::time::timeout(PATIENCE, parts.try_collect::<Vec<Bytes>>()).await?;

    assert!(matches!(fetched, Err(error) if error.kind() == std::io::ErrorKind::TimedOut));
    Ok(())
}

#[tokio::test]
async fn a_refusal_is_a_storage_failure_and_not_a_mistake_of_the_person() -> anyhow::Result<()> {
    let store = serve(Manner::Refusing).await?;
    let file = file_of(1)?;

    let put = store.put(HASH, file.path()).await;
    let read = store.read(HASH, 0..1).await;

    assert!(matches!(put, Err(Error::Storage { is_write: true })));
    assert!(matches!(read, Err(Error::Storage { is_write: false })));
    Ok(())
}

#[tokio::test]
async fn a_large_file_is_stored_in_parts_and_read_back() -> anyhow::Result<()> {
    let bucket = Bucket::new(PART, Flaw::Nothing);
    let store = store_at(bucket.serve().await?, PART as u64)?;
    let file = patterned(5 * PART / 2)?;

    store.put(HASH, file.path()).await?;

    let sent = std::fs::read(file.path())?;
    assert!(bucket.object(&object_key()) == Some(sent.clone()));
    assert_eq!((bucket.parts(), bucket.largest_request()), (3, PART));
    assert!(bucket.unfinished().is_empty());
    let around = PART as u64 - 10..PART as u64 + 10;
    let read = store.read(HASH, around).await?;
    let read: Vec<Bytes> = read.try_collect().await?;
    assert_eq!(read.concat(), sent[PART - 10..PART + 10]);
    Ok(())
}

#[tokio::test]
async fn parts_grow_when_ten_thousand_would_not_hold_the_file() -> anyhow::Result<()> {
    let bucket = Bucket::new(0, Flaw::Nothing);
    let store = store_at(bucket.serve().await?, 1)?;
    let file = patterned(10_001)?;

    store.put(HASH, file.path()).await?;

    assert_eq!((bucket.parts(), bucket.largest_request()), (5_001, 2));
    assert!(bucket.object(&object_key()) == Some(std::fs::read(file.path())?));
    Ok(())
}

#[tokio::test]
async fn the_parts_of_a_broken_upload_are_removed_and_it_is_not_reported_as_stored()
-> anyhow::Result<()> {
    for flaw in [
        Flaw::SecondPartFails,
        Flaw::CompletionFails,
        Flaw::EmptyCompletion,
    ] {
        let bucket = Bucket::new(PART, flaw);
        let store = store_at(bucket.serve().await?, PART as u64)?;

        let put = store.put(HASH, patterned(3 * PART)?.path()).await;

        assert!(matches!(put, Err(Error::Storage { is_write: true })));
        assert!(bucket.parts() > 0);
        assert!(bucket.unfinished().is_empty());
        assert!(bucket.object(&object_key()).is_none());
    }
    Ok(())
}

#[tokio::test]
async fn the_parts_of_an_upload_the_person_left_are_removed() -> anyhow::Result<()> {
    let bucket = Bucket::new(PART, Flaw::SecondPartHangs);
    let store = store_at(bucket.serve().await?, PART as u64)?;
    let file = patterned(3 * PART)?;

    let left = tokio::time::timeout(IDLE / 4, store.put(HASH, file.path())).await;

    assert!(left.is_err());
    assert_eq!(bucket.parts(), 1);
    let removed = async {
        while !bucket.unfinished().is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(PATIENCE, removed).await?;
    Ok(())
}

#[tokio::test]
async fn the_sweep_aborts_only_our_old_unfinished_uploads() -> anyhow::Result<()> {
    let bucket = Bucket::new(0, Flaw::Nothing);
    let store = store_at(bucket.serve().await?, u64::MAX)?;
    let ours = object_key();
    for _ in 0..5 {
        bucket.begin(&ours, "2026-01-01T00:00:00.000Z");
    }
    let running = bucket.begin(&ours, "2999-01-01T00:00:00.000Z");
    let foreign = bucket.begin("photos/cat.png", "2026-01-01T00:00:00.000Z");

    let aborted = store.abort_leftovers(Duration::from_secs(60)).await;

    assert_eq!(aborted?, 5);
    assert_eq!(bucket.unfinished(), [running, foreign]);
    Ok(())
}

#[tokio::test]
async fn an_answer_that_is_not_from_the_store_counts_as_a_failure() -> anyhow::Result<()> {
    let file = file_of(1)?;
    let bucket = Bucket::new(0, Flaw::PutsRedirect);
    let redirecting = store_at(bucket.serve().await?, u64::MAX)?;

    for store in [redirecting, serve(Manner::Page).await?] {
        let put = store.put(HASH, file.path()).await;
        assert!(matches!(put, Err(Error::Storage { is_write: true })));
    }

    let read = serve(Manner::Page).await?.read(HASH, 5..9).await;
    assert!(matches!(read, Err(Error::Storage { is_write: false })));
    Ok(())
}

#[tokio::test]
async fn a_list_that_is_far_too_long_is_not_read_to_its_end() -> anyhow::Result<()> {
    let store = serve(Manner::LongList).await?;

    let swept = store.abort_leftovers(IDLE).await;

    assert!(matches!(swept, Err(Error::Storage { is_write: true })));
    Ok(())
}

#[test]
fn the_settings_of_the_store_show_no_secret() {
    let shown = format!("{:?}", config("http://store.test".to_owned()));

    assert!(shown.contains("http://store.test"));
    assert!(!shown.contains(s3_bucket::SECRET_KEY));
}
