use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, files};

const PROPS: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:prop><oc:checksums/></d:prop></d:propfind>"#;

async fn stored_checksum(harness: &Harness, path: &str) -> bool {
    let xml = harness.propfind(&files(path), "0", PROPS).await.text();
    xml.contains("<oc:checksum>")
}

#[sqlx::test(migrations = "../core/migrations")]
async fn checksums_that_cannot_be_verified_are_not_stored(pool: PgPool) {
    let harness = Harness::new(pool).await;
    for (name, header) in [
        ("md5.txt", "MD5:00000000000000000000000000000000"),
        ("sha256.txt", "SHA256:00"),
        ("junk.txt", "whatever"),
    ] {
        let reply = harness
            .send("PUT", &files(name), &[("oc-checksum", header)], "abc")
            .await;
        assert_eq!(
            reply.status,
            StatusCode::CREATED,
            "{header} must not fail the upload"
        );
        assert!(
            !stored_checksum(&harness, name).await,
            "{header} must not be stored"
        );
        assert_eq!(
            harness
                .send("GET", &files(name), &[], "")
                .await
                .header("oc-checksum"),
            ""
        );
    }
    let good = harness
        .send(
            "PUT",
            &files("sha1.txt"),
            &[(
                "oc-checksum",
                "SHA1:a9993e364706816aba3e25717850c26c9cd0d89d",
            )],
            "abc",
        )
        .await;
    assert_eq!(good.status, StatusCode::CREATED);
    assert!(
        stored_checksum(&harness, "sha1.txt").await,
        "a verified checksum is kept"
    );
    let planted = harness
        .send(
            "PUT",
            &files("planted.txt"),
            &[(
                "oc-checksum",
                "SHA1:0000000000000000000000000000000000000000",
            )],
            "abc",
        )
        .await;
    assert_eq!(planted.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn an_assembled_upload_never_carries_a_client_supplied_checksum(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let uploads = "/remote.php/dav/uploads/alice/sum-1";
    let target = "/remote.php/dav/files/alice/big.bin";
    harness
        .send("MKCOL", uploads, &[("destination", target)], "")
        .await;
    harness
        .send("PUT", &format!("{uploads}/00001"), &[], "abc")
        .await;
    let finish = [
        ("destination", target),
        ("oc-total-length", "3"),
        (
            "oc-checksum",
            "SHA1:0000000000000000000000000000000000000000",
        ),
    ];
    let reply = harness
        .send("MOVE", &format!("{uploads}/.file"), &finish, "")
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text());
    assert!(!stored_checksum(&harness, "big.bin").await);
}
