use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, between, count, files};

const TRASH: &str = "/remote.php/dav/trashbin/alice/trash/";
const PROPS: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:nc="http://nextcloud.org/ns" xmlns:oc="http://owncloud.org/ns"><d:prop><nc:trashbin-filename/><nc:trashbin-original-location/><nc:trashbin-deletion-time/><oc:permissions/><d:displayname/></d:prop></d:propfind>"#;

async fn trashed_href(harness: &Harness) -> String {
    let reply = harness.propfind(TRASH, "1", PROPS).await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS, "{}", reply.text());
    let xml = reply.text();
    let second = xml.split("<d:href>").nth(2).unwrap_or_default();
    between(second, "", "</d:href>").to_owned()
}

#[sqlx::test(migrations = "../core/migrations")]
async fn deleted_files_are_listed_with_trash_properties(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.send("MKCOL", &files("docs"), &[], "").await;
    harness.put("docs/a.txt", "hello").await;
    harness.send("DELETE", &files("docs/a.txt"), &[], "").await;
    let reply = harness.propfind(TRASH, "1", PROPS).await;
    let xml = reply.text();
    assert_eq!(count(&xml, "<d:response>"), 2);
    assert!(xml.contains("<nc:trashbin-filename>a.txt</nc:trashbin-filename>"));
    assert!(
        xml.contains("<nc:trashbin-original-location>docs/a.txt</nc:trashbin-original-location>")
    );
    assert!(xml.contains("<oc:permissions>GD</oc:permissions>"));
    assert!(xml.contains("<nc:trashbin-deletion-time>"));
    let href = trashed_href(&harness).await;
    assert!(
        href.starts_with("/remote.php/dav/trashbin/alice/trash/a.txt.d"),
        "{href}"
    );
    assert_eq!(harness.send("GET", &href, &[], "").await.text(), "hello");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn restore_moves_the_item_back(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "hello").await;
    harness.send("DELETE", &files("a.txt"), &[], "").await;
    let href = trashed_href(&harness).await;
    let restore = [(
        "destination",
        "/remote.php/dav/trashbin/alice/restore/a.txt",
    )];
    let reply = harness.send("MOVE", &href, &restore, "").await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text());
    assert_eq!(
        harness.send("GET", &files("a.txt"), &[], "").await.text(),
        "hello"
    );
    let listing = harness.propfind(TRASH, "1", PROPS).await;
    assert_eq!(count(&listing.text(), "<d:response>"), 1);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn restore_refuses_other_destinations(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "hello").await;
    harness.send("DELETE", &files("a.txt"), &[], "").await;
    let href = trashed_href(&harness).await;
    let elsewhere = [("destination", "/remote.php/dav/files/alice/a.txt")];
    assert_eq!(
        harness.send("MOVE", &href, &elsewhere, "").await.status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn delete_purges_one_item_or_empties_the_bin(pool: PgPool) {
    let harness = Harness::new(pool).await;
    for name in ["a.txt", "b.txt"] {
        harness.put(name, "x").await;
        harness.send("DELETE", &files(name), &[], "").await;
    }
    let href = trashed_href(&harness).await;
    assert_eq!(
        harness.send("DELETE", &href, &[], "").await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        count(
            &harness.propfind(TRASH, "1", PROPS).await.text(),
            "<d:response>"
        ),
        2
    );
    assert_eq!(
        harness.send("DELETE", TRASH, &[], "").await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        count(
            &harness.propfind(TRASH, "1", PROPS).await.text(),
            "<d:response>"
        ),
        1
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_bin_is_read_only_and_private(pool: PgPool) {
    let harness = Harness::new(pool).await;
    assert_eq!(
        harness
            .send("PUT", &format!("{TRASH}x"), &[], "x")
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        harness
            .send("MKCOL", &format!("{TRASH}x"), &[], "")
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    harness.second_user("bob").await;
    let reply = harness
        .propfind("/remote.php/dav/trashbin/bob/trash/", "1", PROPS)
        .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    let home = harness
        .propfind("/remote.php/dav/trashbin/alice/", "1", "")
        .await;
    assert_eq!(count(&home.text(), "<d:response>"), 3);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_client_that_wants_no_trash_still_leaves_the_file_there(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "hello").await;

    let headers = [("x-nc-skip-trashbin", "true")];
    let deleted = harness.send("DELETE", &files("a.txt"), &headers, "").await;

    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    let href = trashed_href(&harness).await;
    assert_eq!(harness.get_text(&href).await, "hello");
}
