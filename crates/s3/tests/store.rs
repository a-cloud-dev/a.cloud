use std::time::Duration;

use acloud_base::Error;
use acloud_files::blobs::{Name, RemoteBlobs};
use acloud_s3::testing::{self, Bucket, Flaw, config};
use acloud_s3::{S3BlobStore, S3Limits};
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::{StreamExt, TryStreamExt};

const HASH: &str = "0123456789012345678901234567890123456789012345678901234567890123";
const BLOB: Name<'static> = Name::Blob(HASH);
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
            format!("<ListMultipartUploadsResult>{filler}<IsTruncated>false</IsTruncated></ListMultipartUploadsResult>").into_response()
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
    store_at(testing::serve(router).await?)
}

fn object_key() -> String {
    config(String::new()).object_key(BLOB)
}

fn store_at(endpoint: String) -> anyhow::Result<S3BlobStore> {
    let limits = S3Limits {
        connect: IDLE,
        idle: IDLE,
        ..S3Limits::default()
    };
    Ok(S3BlobStore::new(config(endpoint), limits)?)
}

fn file_of(megabytes: u64) -> std::io::Result<tempfile::NamedTempFile> {
    let file = tempfile::NamedTempFile::new()?;
    file.as_file().set_len(megabytes * 1024 * 1024)?;
    Ok(file)
}

#[tokio::test]
async fn an_upload_that_takes_longer_than_the_idle_time_stays_alive() -> anyhow::Result<()> {
    let store = serve(Manner::Slow).await?;
    let file = file_of(24)?;

    store.put(BLOB, file.path()).await?;

    assert_eq!(store.sent_bytes(), 24 * 1024 * 1024);
    Ok(())
}

#[tokio::test]
async fn a_download_that_takes_longer_than_the_idle_time_stays_alive() -> anyhow::Result<()> {
    let store = serve(Manner::Slow).await?;

    let (size, parts) = store.fetch(BLOB).await?;

    let parts: Vec<Bytes> = parts.try_collect().await?;
    assert_eq!((size, parts.concat()), (12, b"xxxxxxxxxxxx".to_vec()));
    Ok(())
}

#[tokio::test]
async fn a_store_that_falls_silent_ends_an_upload_that_was_not_read_into_memory()
-> anyhow::Result<()> {
    let store = serve(Manner::Silent).await?;
    let file = file_of(256)?;

    let put = tokio::time::timeout(PATIENCE, store.put(BLOB, file.path())).await?;

    assert!(matches!(put, Err(Error::Storage { is_write: true })));
    assert!(store.sent_bytes() < 64 * 1024 * 1024);
    Ok(())
}

#[tokio::test]
async fn a_store_that_falls_silent_ends_a_download() -> anyhow::Result<()> {
    let store = serve(Manner::Silent).await?;
    let (_, parts) = store.fetch(BLOB).await?;

    let fetched = tokio::time::timeout(PATIENCE, parts.try_collect::<Vec<Bytes>>()).await?;

    assert!(matches!(fetched, Err(error) if error.kind() == std::io::ErrorKind::TimedOut));
    Ok(())
}

#[tokio::test]
async fn a_refusal_is_a_storage_failure_and_not_a_mistake_of_the_person() -> anyhow::Result<()> {
    let store = serve(Manner::Refusing).await?;
    let file = file_of(1)?;

    let put = store.put(BLOB, file.path()).await;
    let read = store.read(BLOB, 0..1).await;

    assert!(matches!(put, Err(Error::Storage { is_write: true })));
    assert!(matches!(read, Err(Error::Storage { is_write: false })));
    Ok(())
}

#[tokio::test]
async fn the_sweep_aborts_only_our_old_unfinished_uploads() -> anyhow::Result<()> {
    let bucket = Bucket::new(0, Flaw::Nothing);
    let store = store_at(bucket.serve().await?)?;
    let ours = object_key();
    for _ in 0..5 {
        bucket.begin(&ours, "2026-01-01T00:00:00.000Z");
    }
    let running = bucket.begin(&ours, "2999-01-01T00:00:00.000Z");
    let piece = config(String::new()).object_key(Name::Piece("holiday"));
    bucket.begin(&piece, "2026-01-01T00:00:00.000Z");
    let foreign = bucket.begin("photos/cat.png", "2026-01-01T00:00:00.000Z");

    let aborted = store.abort_leftovers(Duration::from_secs(60)).await;

    assert_eq!(aborted?, 6);
    assert_eq!(bucket.unfinished(), [running, foreign]);
    Ok(())
}

#[tokio::test]
async fn an_answer_that_is_not_from_the_store_counts_as_a_failure() -> anyhow::Result<()> {
    let file = file_of(1)?;
    let bucket = Bucket::new(0, Flaw::PutsRedirect);
    let redirecting = store_at(bucket.serve().await?)?;

    for store in [redirecting, serve(Manner::Page).await?] {
        let put = store.put(BLOB, file.path()).await;
        assert!(matches!(put, Err(Error::Storage { is_write: true })));
    }

    let read = serve(Manner::Page).await?.read(BLOB, 5..9).await;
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
    assert!(!shown.contains(testing::SECRET_KEY));
}

#[tokio::test]
async fn every_body_is_sent_with_its_hash_and_the_stored_size_is_checked() -> anyhow::Result<()> {
    let file = file_of(1)?;
    for (flaw, is_stored) in [(Flaw::Nothing, true), (Flaw::ShortObjects, false)] {
        let bucket = Bucket::new(0, flaw);
        let store = store_at(bucket.serve().await?)?;
        store.put(BLOB, file.path()).await?;

        let mut parts = store.begin(Name::Piece("holiday")).await?;
        parts.send(file.path()).await?;
        parts.send(file.path()).await?;

        assert_eq!(parts.finish().await.is_ok(), is_stored);
    }
    Ok(())
}

#[tokio::test]
async fn a_part_that_is_refused_once_is_sent_again_and_stored_once() -> anyhow::Result<()> {
    let bucket = Bucket::new(0, Flaw::SecondPartFailsOnce);
    let store = store_at(bucket.serve().await?)?;
    let file = file_of(1)?;

    let mut parts = store.begin(BLOB).await?;
    parts.send(file.path()).await?;
    parts.send(file.path()).await?;
    parts.finish().await?;

    assert_eq!(bucket.sizes(), [2 * 1024 * 1024]);
    assert_eq!(bucket.parts(), 2);
    Ok(())
}

#[tokio::test]
async fn an_object_whose_completion_was_not_answered_counts_as_stored() -> anyhow::Result<()> {
    let bucket = Bucket::new(0, Flaw::CompletionAnswerIsLost);
    let store = store_at(bucket.serve().await?)?;
    let file = file_of(1)?;

    let mut parts = store.begin(BLOB).await?;
    parts.send(file.path()).await?;
    parts.finish().await?;

    assert_eq!(bucket.sizes(), [1024 * 1024]);
    Ok(())
}

#[tokio::test]
async fn a_bucket_that_does_not_exist_is_a_failure_and_not_a_missing_file() -> anyhow::Result<()> {
    let bucket = Bucket::new(0, Flaw::Nothing);
    let mut settings = config(bucket.serve().await?);
    settings.bucket = "elsewhere".to_owned();
    let store = S3BlobStore::new(settings, S3Limits::default())?;

    let read = store.read(BLOB, 0..1).await;
    let deleted = store.delete(BLOB).await;

    assert!(matches!(read, Err(Error::Storage { is_write: false })));
    assert!(matches!(deleted, Err(Error::Storage { is_write: true })));
    Ok(())
}

#[tokio::test]
async fn a_file_that_is_missing_can_be_deleted_and_is_not_found() -> anyhow::Result<()> {
    let bucket = Bucket::new(0, Flaw::Nothing);
    let store = store_at(bucket.serve().await?)?;

    store.delete(BLOB).await?;

    assert!(matches!(store.fetch(BLOB).await, Err(Error::NotFound)));
    Ok(())
}
