use std::path::PathBuf;
use std::time::Duration;

use acloud_core::testing::uploads::upload_caps;
use acloud_core::users::UserUpdate;
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, Terms};
use axum::body::{Body, Bytes};
use axum::http::StatusCode;
use futures_util::{StreamExt, stream};
use sqlx::PgPool;

use crate::common::{Harness, basic, files};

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

fn files_below(folder: &std::path::Path) -> usize {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .map(|found| match found.path().is_dir() {
            true => files_below(&found.path()),
            false => 1,
        })
        .sum()
}

#[sqlx::test(migrations = "../core/migrations")]
async fn an_upload_that_is_not_allowed_stores_nothing(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (bob, secret) = harness.second_user("bob").await;
    let bob_auth = basic("bob", &secret);
    harness.send("MKCOL", &files("docs"), &[], "").await;
    harness.put(&files("docs/a.txt"), "abc").await;
    let (cloud, alice) = (&harness.cloud, harness.user.id);
    let docs = cloud.files().resolve(alice, &["docs".to_owned()]).await;
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: None,
    };
    let docs = docs.unwrap().node.id;
    let shares = cloud.shares();
    let shared = shares.create(alice, docs, Grantee::Person(bob.id), terms);
    shared.await.unwrap();
    let staging = cloud.blobs.staging_directory();
    let root = staging.parent().unwrap().to_path_buf();
    let before = files_below(&root);

    for name in ["new.txt", "a.txt"] {
        let path = format!("/remote.php/dav/files/bob/docs/{name}");
        let body = "stored before anybody asked";
        let refused = harness.send_with(Some(&bob_auth), "PUT", &path, &[], body);
        assert_eq!(refused.await.status, StatusCode::FORBIDDEN, "{name}");
    }

    assert_eq!(files_below(&root), before);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn pieces_are_not_taken_for_a_place_one_may_not_write_to(pool: PgPool) {
    let harness = Harness::new(pool.clone()).await;
    let (bob, secret) = harness.second_user("bob").await;
    let bob_auth = basic("bob", &secret);
    harness.send("MKCOL", &files("docs"), &[], "").await;
    let (cloud, alice) = (&harness.cloud, harness.user.id);
    let docs = cloud.files().resolve(alice, &["docs".to_owned()]).await;
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: None,
    };
    let docs = docs.unwrap().node.id;
    let shares = cloud.shares();
    let shared = shares.create(alice, docs, Grantee::Person(bob.id), terms);
    shared.await.unwrap();
    let bob = Some(bob_auth.as_str());
    let into_docs = ("destination", "/remote.php/dav/files/bob/docs/new.bin");

    let refused = harness
        .send_with(
            bob,
            "MKCOL",
            "/remote.php/dav/uploads/bob/up-1",
            &[into_docs],
            "",
        )
        .await;
    let unnamed = harness
        .send_with(bob, "MKCOL", "/remote.php/dav/uploads/bob/up-2", &[], "")
        .await;

    let nowhere = ("destination", "/remote.php/dav/files/bob/gone/new.bin");
    let missing = harness
        .send_with(
            bob,
            "MKCOL",
            "/remote.php/dav/uploads/bob/up-3",
            &[nowhere],
            "",
        )
        .await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.text());
    assert_eq!(unnamed.status, StatusCode::CREATED);
    assert_eq!(missing.status, StatusCode::CREATED);
    let limits = upload_caps(&pool).await.unwrap();
    let capped = Some(100 * MB as i64);
    assert_eq!(
        limits,
        [("up-2".to_owned(), capped), ("up-3".to_owned(), capped)]
    );
}
