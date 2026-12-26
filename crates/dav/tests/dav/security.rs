use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::Harness;

#[sqlx::test(migrations = "../core/migrations")]
async fn hostile_paths_are_rejected_before_touching_storage(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let base = "/remote.php/dav/files/alice";
    for path in [
        format!("{base}/../bob/x"),
        format!("{base}/%2e%2e/x"),
        format!("{base}/a/./b"),
        format!("{base}/a//b"),
        format!("{base}/a%2Fb"),
        format!("{base}/a%2fb"),
        format!("{base}/a%00b"),
        format!("{base}/a%5Cb"),
        format!("{base}/a%0Ab"),
        format!("{base}/%ff"),
        "/remote.php/webdav/%2E%2E/x".to_owned(),
    ] {
        let reply = harness.send("PUT", &path, &[], "x").await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{path}");
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn double_encoded_names_are_decoded_once(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("%252e%252e", "x").await;
    let listing = harness
        .propfind("/remote.php/dav/files/alice/", "1", "")
        .await;
    assert!(
        listing
            .text()
            .contains("<d:href>/remote.php/dav/files/alice/%252e%252e</d:href>")
    );
    let reply = harness
        .send("GET", "/remote.php/dav/files/alice/%252e%252e", &[], "")
        .await;
    assert_eq!(reply.text(), "x");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn user_content_is_never_sniffed_or_rendered(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("evil.html", "<script>alert(1)</script>").await;
    let reply = harness
        .send("GET", "/remote.php/dav/files/alice/evil.html", &[], "")
        .await;
    assert!(
        reply
            .header("content-disposition")
            .starts_with("attachment;")
    );
    assert_eq!(reply.header("x-content-type-options"), "nosniff");
    assert_eq!(
        reply.header("content-security-policy"),
        "default-src 'none';"
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn internal_failures_hide_their_details(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let node = harness
        .cloud
        .files
        .resolve(harness.user.id, &["a.txt".to_owned()])
        .await
        .unwrap();
    let hash = node.node.content().unwrap();
    std::fs::remove_file(harness.cloud.files.blobs().local(hash).await.unwrap()).unwrap();
    let reply = harness
        .send("GET", "/remote.php/dav/files/alice/a.txt", &[], "")
        .await;
    assert_eq!(reply.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(reply.text().contains("Internal Server Error"));
    assert!(!reply.text().contains(hash));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn names_are_escaped_in_xml_bodies(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("%3Cscript%3E%26.txt", "x").await;
    let reply = harness
        .propfind("/remote.php/dav/files/alice/", "1", "")
        .await;
    let xml = reply.text();
    assert!(xml.contains("<d:displayname>&lt;script&gt;&amp;.txt</d:displayname>"));
    assert!(!xml.contains("<script>"));
}
