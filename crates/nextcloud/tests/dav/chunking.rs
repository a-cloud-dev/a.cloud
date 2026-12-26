use acloud_core::users::UserUpdate;
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, count, files};

fn uploads(path: &str) -> String {
    format!("/remote.php/dav/uploads/alice/{path}")
}

fn destination(path: &str) -> String {
    format!("/remote.php/dav/files/alice/{path}")
}

async fn start(harness: &Harness, id: &str) {
    let reply = harness
        .send(
            "MKCOL",
            &uploads(id),
            &[("destination", &destination("big.bin"))],
            "",
        )
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text());
}

#[sqlx::test(migrations = "../core/migrations")]
async fn chunks_assemble_into_one_file(pool: PgPool) {
    let harness = Harness::new(pool).await;
    start(&harness, "up-1").await;
    for (number, data) in [("00002", "BBBBB"), ("00001", "AAAAA"), ("00003", "CCCCC")] {
        let reply = harness
            .send("PUT", &uploads(&format!("up-1/{number}")), &[], data)
            .await;
        assert_eq!(reply.status, StatusCode::CREATED);
    }
    let headers = [
        ("destination", "/remote.php/dav/files/alice/big.bin"),
        ("oc-total-length", "15"),
        ("x-oc-mtime", "1700000000"),
    ];
    let reply = harness
        .send("MOVE", &uploads("up-1/.file"), &headers, "")
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text());
    assert_eq!(reply.header("x-oc-mtime"), "accepted");
    assert!(reply.header("etag").starts_with('"'));
    assert_eq!(
        harness.send("GET", &files("big.bin"), &[], "").await.text(),
        "AAAAABBBBBCCCCC"
    );
    let gone = harness.propfind(&uploads("up-1"), "1", "").await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn resume_lists_the_chunks_already_stored(pool: PgPool) {
    let harness = Harness::new(pool).await;
    start(&harness, "up-2").await;
    harness
        .send("PUT", &uploads("up-2/00001"), &[], "AAAAA")
        .await;
    harness.send("PUT", &uploads("up-2/00002"), &[], "BB").await;
    let reply = harness.propfind(&uploads("up-2"), "1", "").await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS);
    let xml = reply.text();
    assert!(xml.contains("<d:href>/remote.php/dav/uploads/alice/up-2/00001</d:href>"));
    assert!(xml.contains("<d:getcontentlength>5</d:getcontentlength>"));
    assert!(xml.contains("<d:getcontentlength>2</d:getcontentlength>"));
    assert!(xml.contains("/up-2/.file</d:href>"));
    assert_eq!(count(&xml, "<d:response>"), 4);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_wrong_total_length_is_a_bad_request_and_keeps_the_chunks(pool: PgPool) {
    let harness = Harness::new(pool).await;
    start(&harness, "up-3").await;
    harness
        .send("PUT", &uploads("up-3/00001"), &[], "AAAAA")
        .await;
    let wrong = [
        ("destination", "/remote.php/dav/files/alice/x.bin"),
        ("oc-total-length", "5000"),
    ];
    let reply = harness
        .send("MOVE", &uploads("up-3/.file"), &wrong, "")
        .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{}", reply.text());
    let still = harness.propfind(&uploads("up-3"), "1", "").await;
    assert_eq!(still.status, StatusCode::MULTI_STATUS);
    assert_eq!(
        harness.propfind(&files("x.bin"), "0", "").await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn delete_aborts_an_upload(pool: PgPool) {
    let harness = Harness::new(pool).await;
    start(&harness, "up-4").await;
    harness.send("PUT", &uploads("up-4/00001"), &[], "A").await;
    assert_eq!(
        harness
            .send("DELETE", &uploads("up-4"), &[], "")
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        harness.propfind(&uploads("up-4"), "1", "").await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn upload_folders_follow_upstream_restrictions(pool: PgPool) {
    let harness = Harness::new(pool).await;
    start(&harness, "up-5").await;
    let again = harness.send("MKCOL", &uploads("up-5"), &[], "").await;
    assert_eq!(again.status, StatusCode::METHOD_NOT_ALLOWED);
    let nested = harness.send("MKCOL", &uploads("up-5/sub"), &[], "").await;
    assert_eq!(nested.status, StatusCode::FORBIDDEN);
    let bad_name = harness.send("PUT", &uploads("up-5/abc"), &[], "x").await;
    assert_eq!(bad_name.status, StatusCode::BAD_REQUEST);
    let too_high = harness.send("PUT", &uploads("up-5/10001"), &[], "x").await;
    assert_eq!(too_high.status, StatusCode::BAD_REQUEST);
    let direct = harness.send("PUT", &uploads("loose"), &[], "x").await;
    assert_eq!(direct.status, StatusCode::FORBIDDEN);
    harness.send("PUT", &uploads("up-5/00001"), &[], "x").await;
    for method in ["GET", "COPY"] {
        let reply = harness
            .send(
                method,
                &uploads("up-5/.file"),
                &[("destination", &destination("c"))],
                "",
            )
            .await;
        assert_eq!(reply.status, StatusCode::METHOD_NOT_ALLOWED, "{method}");
    }
    let listing = harness.propfind(&uploads(""), "1", "").await;
    assert_eq!(listing.status, StatusCode::METHOD_NOT_ALLOWED);
    let traversal = harness
        .send("MKCOL", "/remote.php/dav/uploads/alice/..%2Fx", &[], "")
        .await;
    assert_eq!(traversal.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn assembling_respects_overwrite_and_missing_parents(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("exists.bin", "old").await;
    start(&harness, "up-6").await;
    harness
        .send("PUT", &uploads("up-6/00001"), &[], "new")
        .await;
    let no_overwrite = [
        ("destination", "/remote.php/dav/files/alice/exists.bin"),
        ("overwrite", "F"),
    ];
    let reply = harness
        .send("MOVE", &uploads("up-6/.file"), &no_overwrite, "")
        .await;
    assert_eq!(reply.status, StatusCode::PRECONDITION_FAILED);
    let orphan = [(
        "destination",
        "/remote.php/dav/files/alice/missing/dir/x.bin",
    )];
    let reply = harness
        .send("MOVE", &uploads("up-6/.file"), &orphan, "")
        .await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    let overwrite = [("destination", "/remote.php/dav/files/alice/exists.bin")];
    let reply = harness
        .send("MOVE", &uploads("up-6/.file"), &overwrite, "")
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(
        harness
            .send("GET", &files("exists.bin"), &[], "")
            .await
            .text(),
        "new"
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn delete_removes_a_single_chunk(pool: PgPool) {
    let harness = Harness::new(pool).await;
    start(&harness, "up-6").await;
    harness.send("PUT", &uploads("up-6/00001"), &[], "A").await;
    harness.send("PUT", &uploads("up-6/00002"), &[], "B").await;
    let removed = harness
        .send("DELETE", &uploads("up-6/00001"), &[], "")
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);
    let again = harness
        .send("DELETE", &uploads("up-6/00001"), &[], "")
        .await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
    let kept = harness.propfind(&uploads("up-6"), "1", "").await;
    let listing = kept.text();
    assert!(listing.contains("00002") && !listing.contains("00001"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_chunk_counts_as_a_transfer_of_its_person(pool: PgPool) {
    let harness = Harness::new(pool).await;
    start(&harness, "up-7").await;
    let transfers = &harness.cloud.transfers;
    let mut held = Vec::new();
    while let Ok(guard) = transfers.acquire(Some(harness.user.id), "192.0.2.7") {
        held.push(guard);
    }
    let refused = harness.send("PUT", &uploads("up-7/1"), &[], "A").await;
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS);
    drop(held);
    let stored = harness.send("PUT", &uploads("up-7/1"), &[], "A").await;
    assert_eq!(stored.status, StatusCode::CREATED);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_chunk_beyond_the_quota_gets_507_and_leaves_the_others(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let update = UserUpdate {
        display_name: "alice".to_owned(),
        email: None,
        is_admin: true,
        is_disabled: false,
        quota_bytes: Some(4),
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
    start(&harness, "up-8").await;
    let first = harness.send("PUT", &uploads("up-8/1"), &[], "ABC").await;
    assert_eq!(first.status, StatusCode::CREATED);
    let beyond = harness.send("PUT", &uploads("up-8/2"), &[], "DEF").await;
    assert_eq!(beyond.status, StatusCode::INSUFFICIENT_STORAGE);
    let last = harness.send("PUT", &uploads("up-8/2"), &[], "D").await;
    assert_eq!(last.status, StatusCode::CREATED);
}
