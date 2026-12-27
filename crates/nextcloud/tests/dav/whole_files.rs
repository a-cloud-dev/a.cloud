use std::path::PathBuf;
use std::time::Duration;

use acloud_core::users::UserUpdate;
use axum::body::{Body, Bytes};
use axum::http::StatusCode;
use futures_util::{StreamExt, stream};
use sqlx::PgPool;

use crate::common::{Harness, files};

const MB: usize = 1024 * 1024;
const QUOTA: i64 = 3 * 1024 * 1024;

fn bytes_in(folder: &PathBuf) -> u64 {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.metadata().ok())
        .map(|found| found.len())
        .sum()
}

async fn until_staged(harness: &Harness, bytes: u64) {
    let folder = harness.cloud.blobs.staging_directory();
    for _ in 0..400 {
        if bytes_in(&folder) >= bytes {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the first file never arrived");
}

async fn limited(pool: PgPool) -> Harness {
    let harness = Harness::new(pool).await;
    let update = UserUpdate {
        display_name: "alice".to_owned(),
        email: None,
        is_admin: true,
        is_disabled: false,
        quota_bytes: Some(QUOTA),
    };
    let users = &harness.cloud.users;
    users
        .update(
            &acloud_core::iam::By::System("test"),
            harness.user.id,
            &update,
        )
        .await
        .unwrap();
    harness
}

async fn put(harness: &Harness, name: &str, bytes: usize) -> StatusCode {
    let length = bytes.to_string();
    let headers = [("content-length", length.as_str())];
    let body = vec![b'x'; bytes];
    let reply = harness.send("PUT", &files(name), &headers, body).await;
    reply.status
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_file_on_its_way_counts_against_the_quota_on_every_server(pool: PgPool) {
    let harness = limited(pool).await;
    let (first, second) = (harness.replica(), harness.replica());
    let sending = tokio::spawn(async move {
        let pieces = [MB, MB].map(|bytes| Ok::<_, std::io::Error>(Bytes::from(vec![b'x'; bytes])));
        let endless = stream::iter(pieces).chain(stream::pending());
        let body = Body::from_stream(endless);
        first.send("PUT", &files("first.bin"), &[], body).await
    });
    until_staged(&harness, 2 * MB as u64).await;

    let beside = put(&second, "second.bin", 2 * MB).await;
    let small = put(&second, "small.txt", 5).await;
    sending.abort();
    let mut after = beside;
    for _ in 0..200 {
        after = put(&second, "second.bin", 2 * MB).await;
        if after == StatusCode::CREATED {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    assert_eq!(
        (beside, small, after),
        (
            StatusCode::INSUFFICIENT_STORAGE,
            StatusCode::CREATED,
            StatusCode::CREATED
        )
    );
}
