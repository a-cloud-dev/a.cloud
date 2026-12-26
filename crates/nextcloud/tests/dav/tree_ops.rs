use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, files};

fn dest(path: &str) -> String {
    format!("/remote.php/dav/files/alice/{path}")
}

#[sqlx::test(migrations = "../core/migrations")]
async fn mkcol_creates_and_refuses_duplicates(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness.send("MKCOL", &files("d"), &[], "").await;
    assert_eq!(reply.status, StatusCode::CREATED);
    assert!(reply.header("oc-fileid").len() > 8);
    let again = harness.send("MKCOL", &files("d"), &[], "").await;
    assert_eq!(again.status, StatusCode::METHOD_NOT_ALLOWED);
    let orphan = harness.send("MKCOL", &files("x/y"), &[], "").await;
    assert_eq!(orphan.status, StatusCode::CONFLICT);
    let with_body = harness
        .send("MKCOL", &files("z"), &[("content-length", "5")], "hello")
        .await;
    assert_eq!(with_body.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let bad = harness.send("MKCOL", &files("tab%09name"), &[], "").await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn delete_moves_to_the_trash(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let reply = harness.send("DELETE", &files("a.txt"), &[], "").await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(
        harness.send("GET", &files("a.txt"), &[], "").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        harness
            .send("DELETE", &files("a.txt"), &[], "")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        harness.send("DELETE", &files(""), &[], "").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        harness
            .cloud
            .files()
            .trashed(harness.user.id)
            .await
            .unwrap()
            .len(),
        1
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn move_renames_and_overwrites(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let put = harness.put("a.txt", "one").await;
    harness.send("MKCOL", &files("d"), &[], "").await;
    let moved = harness
        .send(
            "MOVE",
            &files("a.txt"),
            &[("destination", &dest("d/b.txt"))],
            "",
        )
        .await;
    assert_eq!(moved.status, StatusCode::CREATED);
    assert_eq!(moved.header("oc-fileid"), put.header("oc-fileid"));
    assert_eq!(
        harness.send("GET", &files("d/b.txt"), &[], "").await.text(),
        "one"
    );
    harness.put("c.txt", "two").await;
    let replace = harness
        .send(
            "MOVE",
            &files("c.txt"),
            &[("destination", &dest("d/b.txt"))],
            "",
        )
        .await;
    assert_eq!(replace.status, StatusCode::NO_CONTENT);
    assert_eq!(
        harness.send("GET", &files("d/b.txt"), &[], "").await.text(),
        "two"
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn overwrite_false_and_cycles_are_refused(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "1").await;
    harness.put("b.txt", "2").await;
    let reply = harness
        .send(
            "MOVE",
            &files("a.txt"),
            &[("destination", &dest("b.txt")), ("overwrite", "F")],
            "",
        )
        .await;
    assert_eq!(reply.status, StatusCode::PRECONDITION_FAILED);
    harness.send("MKCOL", &files("test"), &[], "").await;
    harness.send("MKCOL", &files("test/test"), &[], "").await;
    let parent = harness
        .send(
            "MOVE",
            &files("test/test"),
            &[("destination", &dest("test"))],
            "",
        )
        .await;
    assert_eq!(parent.status, StatusCode::FORBIDDEN);
    let inside = harness
        .send(
            "MOVE",
            &files("test"),
            &[("destination", &dest("test/test/x"))],
            "",
        )
        .await;
    assert_eq!(inside.status, StatusCode::FORBIDDEN);
    let same = harness
        .send(
            "MOVE",
            &files("a.txt"),
            &[("destination", &dest("a.txt"))],
            "",
        )
        .await;
    assert_eq!(same.status, StatusCode::FORBIDDEN);
    let backslash = harness
        .send(
            "MOVE",
            &files("a.txt"),
            &[("destination", &dest("x%5Cy"))],
            "",
        )
        .await;
    assert_eq!(backslash.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn copy_duplicates_content(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let put = harness.put("a.txt", "one").await;
    let copied = harness
        .send(
            "COPY",
            &files("a.txt"),
            &[("destination", &dest("b.txt"))],
            "",
        )
        .await;
    assert_eq!(copied.status, StatusCode::CREATED);
    assert_ne!(copied.header("oc-fileid"), put.header("oc-fileid"));
    assert_eq!(
        harness.send("GET", &files("a.txt"), &[], "").await.text(),
        "one"
    );
    assert_eq!(
        harness.send("GET", &files("b.txt"), &[], "").await.text(),
        "one"
    );
    let again = harness
        .send(
            "COPY",
            &files("a.txt"),
            &[("destination", &dest("b.txt"))],
            "",
        )
        .await;
    assert_eq!(again.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn destinations_must_stay_on_this_server_and_user(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "1").await;
    let absolute = format!("https://cloud.test{}", dest("c.txt"));
    let ok = harness
        .send("COPY", &files("a.txt"), &[("destination", &absolute)], "")
        .await;
    assert_eq!(ok.status, StatusCode::CREATED);
    let elsewhere = "https://evil.test/remote.php/dav/files/alice/d.txt";
    let reply = harness
        .send("COPY", &files("a.txt"), &[("destination", elsewhere)], "")
        .await;
    assert_eq!(reply.status, StatusCode::BAD_GATEWAY);
    let other_user = "/remote.php/dav/files/bob/d.txt";
    let reply = harness
        .send("COPY", &files("a.txt"), &[("destination", other_user)], "")
        .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    let outside = "/index.php/x";
    let reply = harness
        .send("COPY", &files("a.txt"), &[("destination", outside)], "")
        .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    let missing = harness.send("COPY", &files("a.txt"), &[], "").await;
    assert_eq!(missing.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn shallow_copy_of_a_collection_leaves_its_members_behind(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.send("MKCOL", &files("src"), &[], "").await;
    harness.put("src/foo", "x").await;
    let target = [("destination", dest("dst")), ("depth", "0".to_owned())];
    let headers = [
        (target[0].0, target[0].1.as_str()),
        (target[1].0, target[1].1.as_str()),
    ];
    let reply = harness.send("COPY", &files("src"), &headers, "").await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text());
    assert_eq!(
        harness.send("GET", &files("dst/foo"), &[], "").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        harness.send("GET", &files("src/foo"), &[], "").await.text(),
        "x"
    );
    harness.put("dst/stays", "y").await;
    let again = harness.send("COPY", &files("src"), &headers, "").await;
    assert_eq!(again.status, StatusCode::NO_CONTENT);
    assert_eq!(
        harness
            .send("GET", &files("dst/stays"), &[], "")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let deep = harness
        .send(
            "COPY",
            &files("src"),
            &[("destination", &dest("deep")), ("depth", "infinity")],
            "",
        )
        .await;
    assert_eq!(deep.status, StatusCode::CREATED);
    assert_eq!(
        harness
            .send("GET", &files("deep/foo"), &[], "")
            .await
            .text(),
        "x"
    );
    let odd = harness
        .send(
            "COPY",
            &files("src"),
            &[("destination", &dest("odd")), ("depth", "1")],
            "",
        )
        .await;
    assert_eq!(odd.status, StatusCode::BAD_REQUEST);
    let file = harness.put("plain.txt", "p").await;
    assert_eq!(file.status, StatusCode::CREATED);
    let shallow_file = harness
        .send(
            "COPY",
            &files("plain.txt"),
            &[("destination", &dest("plain2.txt")), ("depth", "0")],
            "",
        )
        .await;
    assert_eq!(shallow_file.status, StatusCode::CREATED);
    assert_eq!(
        harness
            .send("GET", &files("plain2.txt"), &[], "")
            .await
            .text(),
        "p"
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_fragment_in_the_request_target_is_dropped_and_the_delete_stays_recoverable(
    pool: PgPool,
) {
    let harness = Harness::new(pool).await;
    harness.send("MKCOL", &files("frag"), &[], "").await;
    harness.put("frag/inside.txt", "x").await;
    let reply = harness
        .send("DELETE", "/remote.php/dav/files/alice/frag/#ment", &[], "")
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(
        harness
            .send("GET", &files("frag/inside.txt"), &[], "")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        harness
            .cloud
            .files()
            .trashed(harness.user.id)
            .await
            .unwrap()
            .len(),
        1
    );
    let named = harness.send("MKCOL", &files("frag%23ment"), &[], "").await;
    assert_eq!(named.status, StatusCode::CREATED);
    let encoded = harness
        .send("DELETE", &files("frag%23ment/"), &[], "")
        .await;
    assert_eq!(encoded.status, StatusCode::NO_CONTENT);
}
