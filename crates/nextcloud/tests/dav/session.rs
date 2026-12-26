use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, files};

async fn expect_new_root_etag(harness: &Harness, seen: &mut Vec<String>, step: &str) {
    let etag = harness.root_etag().await;
    assert!(
        !seen.contains(&etag),
        "root etag did not change after {step}"
    );
    seen.push(etag);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn desktop_client_session_changes_the_root_etag_every_time(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let mut seen = vec![harness.root_etag().await];
    let status = harness
        .propfind("/remote.php/dav/files/alice/", "1", "")
        .await;
    assert_eq!(status.status, StatusCode::MULTI_STATUS);
    assert_eq!(
        harness.root_etag().await,
        seen[0],
        "reads must not change the etag"
    );

    let reply = harness.send("MKCOL", &files("Documents"), &[], "").await;
    assert_eq!(reply.status, StatusCode::CREATED);
    expect_new_root_etag(&harness, &mut seen, "MKCOL").await;

    let put = [
        ("x-oc-mtime", "1700000000"),
        (
            "oc-checksum",
            "SHA1:a9993e364706816aba3e25717850c26c9cd0d89d",
        ),
    ];
    let reply = harness
        .send("PUT", &files("Documents/note.txt"), &put, "abc")
        .await;
    assert_eq!(reply.status, StatusCode::CREATED);
    expect_new_root_etag(&harness, &mut seen, "PUT").await;

    let reply = harness
        .send(
            "PUT",
            &files("Documents/note.txt"),
            &[("if-match", reply.header("etag"))],
            "abcd",
        )
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    expect_new_root_etag(&harness, &mut seen, "overwriting PUT").await;

    let start = [(
        "destination",
        "/remote.php/dav/files/alice/Documents/big.bin",
    )];
    let uploads = "/remote.php/dav/uploads/alice/sync-1";
    assert_eq!(
        harness.send("MKCOL", uploads, &start, "").await.status,
        StatusCode::CREATED
    );
    for (number, data) in [("00001", "0123456789"), ("00002", "abcdefghij")] {
        let reply = harness
            .send("PUT", &format!("{uploads}/{number}"), &[], data)
            .await;
        assert_eq!(reply.status, StatusCode::CREATED);
    }
    assert_eq!(
        harness.root_etag().await,
        *seen.last().unwrap(),
        "pending chunks are invisible"
    );
    let finish = [
        (
            "destination",
            "/remote.php/dav/files/alice/Documents/big.bin",
        ),
        ("oc-total-length", "20"),
        ("x-oc-mtime", "1700000100"),
    ];
    let reply = harness
        .send("MOVE", &format!("{uploads}/.file"), &finish, "")
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text());
    expect_new_root_etag(&harness, &mut seen, "chunked MOVE").await;

    let rename = [(
        "destination",
        "/remote.php/dav/files/alice/Documents/renamed.bin",
    )];
    let reply = harness
        .send("MOVE", &files("Documents/big.bin"), &rename, "")
        .await;
    assert_eq!(reply.status, StatusCode::CREATED);
    expect_new_root_etag(&harness, &mut seen, "MOVE").await;

    let reply = harness
        .send("DELETE", &files("Documents/renamed.bin"), &[], "")
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    expect_new_root_etag(&harness, &mut seen, "DELETE").await;

    let listing = harness
        .propfind("/remote.php/dav/files/alice/Documents/", "1", "")
        .await;
    assert!(listing.text().contains("note.txt") && !listing.text().contains("renamed.bin"));
    let content = harness
        .send("GET", &files("Documents/note.txt"), &[], "")
        .await;
    assert_eq!(content.text(), "abcd");
}
