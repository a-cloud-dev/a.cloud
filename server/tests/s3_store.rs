use std::sync::{Arc, Mutex};
use std::time::Duration;

use acloud_base::Error;
use acloud_files::blobs::RemoteBlobs;
use app::services::s3::{S3BlobStore, S3Config, S3Limits};
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;

const HASH: &str = "0123456789012345678901234567890123456789012345678901234567890123";
const IDLE: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(30);
const PART: usize = 512 * 1024;
const PART_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Clone, Copy)]
enum Manner {
    Slow,
    Silent,
    Refusing,
}

async fn take(manner: Manner, request: Request) -> Response {
    let is_read = request.method() == Method::GET;
    match manner {
        Manner::Refusing => StatusCode::FORBIDDEN.into_response(),
        Manner::Silent if is_read => {
            let first = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("a"))]);
            Body::from_stream(first.chain(futures_util::stream::pending())).into_response()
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
            Body::from_stream(parts).into_response()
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
            StatusCode::OK.into_response()
        }
    }
}

async fn serve(manner: Manner) -> S3BlobStore {
    let router = Router::new().fallback(move |request| take(manner, request));
    store_at(router, u64::MAX).await
}

async fn store_at(router: Router, part_bytes: u64) -> S3BlobStore {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a free port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move { axum::serve(listener, router).await });
    let config = S3Config {
        endpoint: format!("http://{address}"),
        bucket: "test".to_owned(),
        region: "test-1".to_owned(),
        prefix: String::new(),
        access_key: "test-access".to_owned(),
        secret_key: "test-secret".to_owned(),
        force_path_style: true,
    };
    let limits = S3Limits {
        connect: IDLE,
        idle: IDLE,
        part_bytes,
    };
    S3BlobStore::new(config, limits).expect("a store")
}

fn file_of(megabytes: u64) -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().expect("a file");
    file.as_file()
        .set_len(megabytes * 1024 * 1024)
        .expect("a sparse file");
    file
}

#[tokio::test]
async fn an_upload_that_takes_longer_than_the_idle_time_stays_alive() {
    let store = serve(Manner::Slow).await;
    let file = file_of(24);

    store.put(HASH, file.path()).await.expect("stored");

    assert_eq!(store.sent_bytes(), 24 * 1024 * 1024);
}

#[tokio::test]
async fn a_download_that_takes_longer_than_the_idle_time_stays_alive() {
    let store = serve(Manner::Slow).await;
    let folder = tempfile::tempdir().expect("a folder");
    let target = folder.path().join("fetched");

    store.fetch(HASH, &target).await.expect("fetched");

    assert_eq!(std::fs::read(target).expect("read"), b"xxxxxxxxxxxx");
}

#[tokio::test]
async fn a_store_that_falls_silent_ends_an_upload_that_was_not_read_into_memory() {
    let store = serve(Manner::Silent).await;
    let file = file_of(256);

    let put = tokio::time::timeout(PATIENCE, store.put(HASH, file.path()))
        .await
        .expect("an end");

    assert!(matches!(put, Err(Error::Storage { is_write: true })));
    assert!(store.sent_bytes() < 64 * 1024 * 1024);
}

#[tokio::test]
async fn a_store_that_falls_silent_ends_a_download() {
    let store = serve(Manner::Silent).await;
    let folder = tempfile::tempdir().expect("a folder");

    let fetched = tokio::time::timeout(PATIENCE, store.fetch(HASH, &folder.path().join("f")))
        .await
        .expect("an end");

    assert!(matches!(fetched, Err(Error::Storage { is_write: false })));
}

#[tokio::test]
async fn a_refusal_is_a_storage_failure_and_not_a_mistake_of_the_person() {
    let store = serve(Manner::Refusing).await;
    let file = file_of(1);

    let put = store.put(HASH, file.path()).await;
    let read = store.read(HASH, 0..1).await;

    assert!(matches!(put, Err(Error::Storage { is_write: true })));
    assert!(matches!(read, Err(Error::Storage { is_write: false })));
}

type Seen = Arc<Mutex<Vec<String>>>;

#[derive(Clone, Copy, PartialEq)]
enum Flaw {
    Nothing,
    SecondPart,
    Completion,
}

async fn take_parts(flaw: Flaw, seen: Seen, request: Request) -> Response {
    let method = request.method().clone();
    let query = request.uri().query().unwrap_or_default().to_owned();
    let body = axum::body::to_bytes(request.into_body(), usize::MAX)
        .await
        .expect("a body");
    let note = if method == Method::POST && query.starts_with("uploadId=") {
        format!("{method} {query} {}", String::from_utf8_lossy(&body))
    } else {
        format!("{method} {query} {}", body.len())
    };
    seen.lock().expect("notes").push(note);
    match method {
        Method::POST if query == "uploads=" => {
            "<Result><UploadId>one+two</UploadId></Result>".into_response()
        }
        Method::POST if flaw == Flaw::Completion => {
            "<Error><Code>InternalError</Code></Error>".into_response()
        }
        Method::PUT if flaw == Flaw::SecondPart && query.starts_with("partNumber=2&") => {
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
        Method::PUT => ([("etag", "\"tag\"")], "").into_response(),
        _ => "<Result/>".into_response(),
    }
}

async fn put_in_parts(flaw: Flaw) -> (acloud_base::Result<()>, Vec<String>) {
    let seen = Seen::default();
    let notes = Arc::clone(&seen);
    let router =
        Router::new().fallback(move |request| take_parts(flaw, Arc::clone(&notes), request));
    let store = store_at(router, PART_BYTES).await;
    let file = file_of(12);
    let put = store.put(HASH, file.path()).await;
    let seen = seen.lock().expect("notes").clone();
    (put, seen)
}

#[tokio::test]
async fn a_large_file_is_stored_in_parts() {
    let (put, seen) = put_in_parts(Flaw::Nothing).await;

    put.expect("stored");
    assert_eq!(seen.len(), 5);
    assert_eq!(seen[1], "PUT partNumber=1&uploadId=one%2Btwo 5242880");
    assert_eq!(seen[3], "PUT partNumber=3&uploadId=one%2Btwo 2097152");
    assert!(seen[4].contains("<PartNumber>3</PartNumber><ETag>\"tag\"</ETag>"));
}

#[tokio::test]
async fn a_failed_part_aborts_the_upload_and_is_not_reported_as_stored() {
    for flaw in [Flaw::SecondPart, Flaw::Completion] {
        let (put, seen) = put_in_parts(flaw).await;

        assert!(matches!(put, Err(Error::Storage { is_write: true })));
        assert_eq!(
            seen.last().map(String::as_str),
            Some("DELETE uploadId=one%2Btwo 0")
        );
    }
}
