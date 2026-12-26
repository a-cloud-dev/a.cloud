use acloud_core::users::UserUpdate;
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, between, files};

#[sqlx::test(migrations = "../core/migrations")]
async fn put_creates_then_overwrites_with_etags(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let created = harness.put("a.txt", "one").await;
    assert_eq!(created.status, StatusCode::CREATED);
    assert!(created.header("etag").starts_with('"'));
    assert_eq!(created.header("etag"), created.header("oc-etag"));
    assert!(created.header("oc-fileid").starts_with("0000"));
    let replaced = harness.put("a.txt", "two!").await;
    assert_eq!(replaced.status, StatusCode::NO_CONTENT);
    assert_ne!(replaced.header("etag"), created.header("etag"));
    assert_eq!(replaced.header("oc-fileid"), created.header("oc-fileid"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn conditional_puts_are_enforced(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let created = harness.put("a.txt", "one").await;
    let url = files("a.txt");
    let reply = harness
        .send("PUT", &url, &[("if-none-match", "*")], "x")
        .await;
    assert_eq!(reply.status, StatusCode::PRECONDITION_FAILED);
    let reply = harness
        .send("PUT", &url, &[("if-match", "\"stale\"")], "x")
        .await;
    assert_eq!(reply.status, StatusCode::PRECONDITION_FAILED);
    let fresh = created.header("etag").to_owned();
    let reply = harness
        .send("PUT", &url, &[("if-match", &fresh)], "x")
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    let reply = harness
        .send("PUT", &files("new.txt"), &[("if-none-match", "*")], "x")
        .await;
    assert_eq!(reply.status, StatusCode::CREATED);
    let reply = harness
        .send("PUT", &files("ghost.txt"), &[("if-match", "\"x\"")], "x")
        .await;
    assert_eq!(reply.status, StatusCode::PRECONDITION_FAILED);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn missing_parents_conflict_unless_auto_mkcol_is_set(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness.put("no/such/dir/a.txt", "x").await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert!(reply.text().contains("Sabre\\DAV\\Exception\\Conflict"));
    let reply = harness
        .send(
            "PUT",
            &files("auto/made/a.txt"),
            &[("x-nc-webdav-auto-mkcol", "1")],
            "x",
        )
        .await;
    assert_eq!(reply.status, StatusCode::CREATED);
    let listing = harness.propfind(&files("auto/made"), "1", "").await;
    assert!(listing.text().contains("auto/made/a.txt"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn client_mtime_is_honoured_and_validated(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness
        .send("PUT", &files("m.txt"), &[("x-oc-mtime", "1136214245")], "x")
        .await;
    assert_eq!(reply.status, StatusCode::CREATED);
    assert_eq!(reply.header("x-oc-mtime"), "accepted");
    let listing = harness.propfind(&files("m.txt"), "0", "").await;
    assert!(listing.text().contains("Mon, 02 Jan 2006 15:04:05 GMT"));
    for bad in ["soon", "0x10", "100"] {
        let reply = harness
            .send("PUT", &files("bad.txt"), &[("x-oc-mtime", bad)], "x")
            .await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn checksums_and_total_length_are_verified(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let sha = "SHA1:a9993e364706816aba3e25717850c26c9cd0d89d";
    let reply = harness
        .send("PUT", &files("c.txt"), &[("oc-checksum", sha)], "abc")
        .await;
    assert_eq!(reply.status, StatusCode::CREATED);
    let reply = harness
        .send(
            "PUT",
            &files("c2.txt"),
            &[("oc-checksum", "SHA1:0000")],
            "abc",
        )
        .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    let missing = harness.propfind(&files("c2.txt"), "0", "").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    let reply = harness
        .send("PUT", &files("t.txt"), &[("oc-total-length", "10")], "abc")
        .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn uploads_beyond_the_quota_get_507(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let update = UserUpdate {
        display_name: "alice".to_owned(),
        email: None,
        is_admin: true,
        is_disabled: false,
        quota_bytes: Some(4),
    };
    harness
        .cloud
        .users
        .update(
            &acloud_core::iam::By::System("test"),
            harness.user.id,
            &update,
        )
        .await
        .unwrap();
    let reply = harness.put("big.txt", "0123456789").await;
    assert_eq!(reply.status, StatusCode::INSUFFICIENT_STORAGE);
    assert!(reply.text().contains("InsufficientStorage"));
    let reply = harness
        .send(
            "PUT",
            &files("hinted.txt"),
            &[("oc-total-length", "9999")],
            "x",
        )
        .await;
    assert_eq!(reply.status, StatusCode::INSUFFICIENT_STORAGE);
    assert_eq!(
        harness.put("ok.txt", "123").await.status,
        StatusCode::CREATED
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn get_serves_content_ranges_and_security_headers(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let put = harness.put("g.txt", "0123456789").await;
    let url = files("g.txt");
    let full = harness.send("GET", &url, &[], "").await;
    assert_eq!(full.status, StatusCode::OK);
    assert_eq!(full.text(), "0123456789");
    assert_eq!(full.header("content-type"), "text/plain");
    assert_eq!(full.header("etag"), put.header("etag"));
    assert_eq!(full.header("accept-ranges"), "bytes");
    assert_eq!(
        full.header("content-disposition"),
        "attachment; filename*=UTF-8''g.txt; filename=\"g.txt\""
    );
    assert_eq!(full.header("x-content-type-options"), "nosniff");
    assert_eq!(
        full.header("content-security-policy"),
        "default-src 'none';"
    );
    assert!(between(full.header("last-modified"), "", " GMT").len() > 10);
    let part = harness
        .send("GET", &url, &[("range", "bytes=2-4")], "")
        .await;
    assert_eq!(part.status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(part.text(), "234");
    assert_eq!(part.header("content-range"), "bytes 2-4/10");
    let tail = harness
        .send("GET", &url, &[("range", "bytes=-3")], "")
        .await;
    assert_eq!(tail.text(), "789");
    let open = harness
        .send("GET", &url, &[("range", "bytes=8-")], "")
        .await;
    assert_eq!(open.text(), "89");
    let bad = harness
        .send("GET", &url, &[("range", "bytes=50-")], "")
        .await;
    assert_eq!(bad.status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(bad.header("content-range"), "bytes */10");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn conditional_gets_and_head(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let put = harness.put("g.txt", "hello").await;
    let url = files("g.txt");
    let etag = put.header("etag").to_owned();
    let reply = harness
        .send("GET", &url, &[("if-none-match", &etag)], "")
        .await;
    assert_eq!(reply.status, StatusCode::NOT_MODIFIED);
    assert!(reply.bytes.is_empty());
    let since = harness
        .send(
            "GET",
            &url,
            &[("if-modified-since", "Fri, 01 Jan 2100 00:00:00 GMT")],
            "",
        )
        .await;
    assert_eq!(since.status, StatusCode::NOT_MODIFIED);
    let old = harness
        .send(
            "GET",
            &url,
            &[("if-modified-since", "Thu, 01 Jan 1970 00:00:00 GMT")],
            "",
        )
        .await;
    assert_eq!(old.status, StatusCode::OK);
    let head = harness.send("HEAD", &url, &[], "").await;
    assert_eq!(head.status, StatusCode::OK);
    assert_eq!(head.header("content-length"), "5");
    assert!(head.bytes.is_empty());
    let missing = harness.send("GET", &files("nope"), &[], "").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn large_bodies_stream_to_storage(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let big = "x".repeat(3 * 1024 * 1024 + 17);
    assert_eq!(
        harness.put("big.bin", &big).await.status,
        StatusCode::CREATED
    );
    let back = harness
        .send("GET", &files("big.bin"), &[("range", "bytes=3145728-")], "")
        .await;
    assert_eq!(back.text().len(), 17);
    let listing = harness.propfind(&files("big.bin"), "0", "").await;
    assert!(listing.text().contains(&format!(
        "<d:getcontentlength>{}</d:getcontentlength>",
        big.len()
    )));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_times_of_a_phone_have_a_fraction(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let headers = [
        ("x-oc-mtime", "1136214245.987654"),
        ("x-oc-ctime", "1136214240.5"),
    ];

    let reply = harness.send("PUT", &files("p.jpg"), &headers, "x").await;

    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text());
    assert_eq!(reply.header("x-oc-mtime"), "accepted");
    let listing = harness.propfind(&files("p.jpg"), "0", "").await;
    assert!(listing.text().contains("Mon, 02 Jan 2006 15:04:05 GMT"));
}
