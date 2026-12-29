use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, basic, between, count};

const PROPS: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:nc="http://nextcloud.org/ns" xmlns:oc="http://owncloud.org/ns"><d:prop><nc:mount-type/><nc:group-folder-id/><oc:permissions/></d:prop></d:propfind>"#;

async fn staffed(harness: &Harness, role: i32) -> (i64, String) {
    staffed_with(harness, role, None).await
}

async fn staffed_with(harness: &Harness, role: i32, quota: Option<i64>) -> (i64, String) {
    let (bob, secret) = harness.second_user("bob").await;
    let group = acloud_core::testing::groups::create(&harness.cloud, "staff")
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&harness.cloud, group.id, &[bob.id])
        .await
        .unwrap();
    let team = harness
        .cloud
        .teams
        .create("Marketing", quota)
        .await
        .unwrap();
    harness
        .cloud
        .teams
        .set_group(
            team.id,
            group.id,
            acloud_files::Permissions::from_bits(role),
        )
        .await
        .unwrap();
    (team.id, basic("bob", &secret))
}

#[sqlx::test(migrations = "../core/migrations")]
async fn members_see_the_team_folder_as_a_group_mount_and_can_work_in_it(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (team, bob) = staffed(&harness, 15).await;

    let listed = harness
        .send_with(
            Some(&bob),
            "PROPFIND",
            "/remote.php/dav/files/bob/",
            &[("depth", "1"), ("content-type", "application/xml")],
            PROPS.to_owned(),
        )
        .await;
    assert_eq!(listed.status, StatusCode::MULTI_STATUS, "{}", listed.text());
    let xml = listed.text();
    assert!(
        xml.contains("/remote.php/dav/files/bob/Marketing/"),
        "{xml}"
    );
    assert!(
        xml.contains("<nc:mount-type>group</nc:mount-type>"),
        "{xml}"
    );
    assert!(
        xml.contains(&format!("<nc:group-folder-id>{team}</nc:group-folder-id>")),
        "{xml}"
    );

    let put = harness
        .send_with(
            Some(&bob),
            "PUT",
            "/remote.php/dav/files/bob/Marketing/plan.txt",
            &[],
            "launch".to_owned(),
        )
        .await;
    assert!(put.status.is_success(), "{}", put.text());
    let read = harness
        .send_with(
            Some(&bob),
            "GET",
            "/remote.php/dav/files/bob/Marketing/plan.txt",
            &[],
            "",
        )
        .await;
    assert_eq!(read.text(), "launch");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn viewers_cannot_write_and_outsiders_see_nothing(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (_, bob) = staffed(&harness, 1).await;
    let put = harness
        .send_with(
            Some(&bob),
            "PUT",
            "/remote.php/dav/files/bob/Marketing/x.txt",
            &[],
            "x".to_owned(),
        )
        .await;
    assert_eq!(put.status, StatusCode::FORBIDDEN);

    let outside = harness
        .send(
            "PROPFIND",
            "/remote.php/dav/files/alice/",
            &[("depth", "1"), ("content-type", "application/xml")],
            PROPS.to_owned(),
        )
        .await;
    assert_eq!(count(&outside.text(), "Marketing"), 0);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_team_trash_is_listed_for_editors_and_restores_over_dav(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (_, bob) = staffed(&harness, 15).await;
    let url = "/remote.php/dav/files/bob/Marketing/gone.txt";
    harness
        .send_with(Some(&bob), "PUT", url, &[], "bye".to_owned())
        .await;
    let deleted = harness.send_with(Some(&bob), "DELETE", url, &[], "").await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);

    let trash = "/remote.php/dav/trashbin/bob/trash/";
    let props = r#"<d:propfind xmlns:d="DAV:"><d:prop><d:displayname/></d:prop></d:propfind>"#;
    let listed = harness
        .send_with(
            Some(&bob),
            "PROPFIND",
            trash,
            &[("depth", "1"), ("content-type", "application/xml")],
            props.to_owned(),
        )
        .await;
    let xml = listed.text();
    assert_eq!(count(&xml, "<d:response>"), 2, "{xml}");
    let second = xml.split("<d:href>").nth(2).unwrap_or_default();
    let href = between(second, "", "</d:href>").to_owned();
    assert!(href.contains("gone.txt.d"), "{href}");

    let restored = harness
        .send_with(
            Some(&bob),
            "MOVE",
            &href,
            &[(
                "destination",
                "https://cloud.test/remote.php/dav/trashbin/bob/restore/gone.txt",
            )],
            "",
        )
        .await;
    assert!(restored.status.is_success(), "{}", restored.text());
    let back = harness.send_with(Some(&bob), "GET", url, &[], "").await;
    assert_eq!(back.text(), "bye");
}

const ROOT_ETAG: &str = r#"<d:propfind xmlns:d="DAV:"><d:prop><d:getetag/></d:prop></d:propfind>"#;

async fn root_etag(harness: &Harness, auth: &str) -> String {
    let reply = harness
        .send_with(
            Some(auth),
            "PROPFIND",
            "/remote.php/dav/files/bob/",
            &[("depth", "0"), ("content-type", "application/xml")],
            ROOT_ETAG.to_owned(),
        )
        .await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS, "{}", reply.text());
    between(&reply.text(), "<d:getetag>", "</d:getetag>").to_owned()
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_change_of_group_membership_changes_the_root_etag_at_once(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (_, bob) = staffed(&harness, 15).await;
    let group = acloud_core::testing::groups::list(&harness.cloud)
        .await
        .unwrap()
        .remove(0)
        .id;
    let bob_id = harness
        .cloud
        .users
        .find_by_username("bob")
        .await
        .unwrap()
        .id;
    let before = root_etag(&harness, &bob).await;

    acloud_core::testing::groups::set_members(&harness.cloud, group, &[])
        .await
        .unwrap();
    let removed = root_etag(&harness, &bob).await;
    acloud_core::testing::groups::set_members(&harness.cloud, group, &[bob_id])
        .await
        .unwrap();
    let added = root_etag(&harness, &bob).await;

    assert_ne!(before, removed);
    assert_ne!(removed, added);
    assert_eq!(root_etag(&harness, &bob).await, added);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_hidden_account_never_shows_and_a_full_folder_is_named(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (_, bob) = staffed_with(&harness, 15, Some(8)).await;
    let owner = r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:prop><oc:owner-id/><oc:owner-display-name/></d:prop></d:propfind>"#;
    let listed = harness
        .send_with(
            Some(&bob),
            "PROPFIND",
            "/remote.php/dav/files/bob/Marketing",
            &[("depth", "0"), ("content-type", "application/xml")],
            owner.to_owned(),
        )
        .await;
    let xml = listed.text();
    assert!(
        xml.contains("<oc:owner-id>Marketing</oc:owner-id>"),
        "{xml}"
    );
    assert!(!xml.contains("~team"), "{xml}");

    let first = harness
        .send_with(
            Some(&bob),
            "PUT",
            "/remote.php/dav/files/bob/Marketing/a.txt",
            &[],
            "12345".to_owned(),
        )
        .await;
    assert!(first.status.is_success());
    let full = harness
        .send_with(
            Some(&bob),
            "PUT",
            "/remote.php/dav/files/bob/Marketing/b.txt",
            &[],
            "123456789".to_owned(),
        )
        .await;
    assert_eq!(full.status, StatusCode::INSUFFICIENT_STORAGE);
    assert!(
        full.text().contains("The team folder Marketing is full"),
        "{}",
        full.text()
    );
    assert!(!full.text().contains("~team"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_move_out_of_a_team_folder_is_a_copy_and_the_original_lies_in_the_bin(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (_, bob) = staffed(&harness, 15).await;
    let inside = "/remote.php/dav/files/bob/Marketing/plan.txt";
    let home = "/remote.php/dav/files/bob/plan.txt";
    let made = harness
        .send_with(Some(&bob), "PUT", inside, &[], "plan".to_owned())
        .await;

    let moved = harness
        .send_with(
            Some(&bob),
            "MOVE",
            inside,
            &[("destination", home)],
            String::new(),
        )
        .await;

    assert_eq!(moved.status, StatusCode::CREATED, "{}", moved.text());
    assert_ne!(moved.header("oc-fileid"), made.header("oc-fileid"));
    let gone = harness
        .send_with(Some(&bob), "GET", inside, &[], String::new())
        .await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    let taken = harness
        .send_with(Some(&bob), "GET", home, &[], String::new())
        .await;
    assert_eq!(taken.text(), "plan");
    let bin = harness
        .send_with(
            Some(&bob),
            "PROPFIND",
            "/remote.php/dav/trashbin/bob/trash/",
            &[("depth", "1")],
            String::new(),
        )
        .await;
    assert!(bin.text().contains("plan.txt"), "{}", bin.text());
}
