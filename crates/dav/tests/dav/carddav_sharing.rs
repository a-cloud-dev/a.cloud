use acloud_core::collections::Role;
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::carddav::{BOOK, card, put};
use crate::common::Harness;

const BOB: &str = "/remote.php/dav/addressbooks/users/bob/";

#[sqlx::test(migrations = "../core/migrations")]
async fn a_shared_address_book_shows_up_for_the_sharee_with_the_right_privileges(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (bob, secret) = harness.second_user("bob").await;
    let collections = &harness.cloud.collections;
    put(
        &harness,
        &format!("{BOOK}contacts/open.vcf"),
        &card("open", "Ada"),
    )
    .await;
    collections
        .share_with_user(harness.user.id, "contacts", bob.id, Role::View)
        .await
        .unwrap();
    let props = r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:prop><d:displayname/><oc:owner-principal/><oc:read-only/><d:current-user-privilege-set/></d:prop></d:propfind>"#;
    let home = harness
        .send_as(
            "bob",
            &secret,
            "PROPFIND",
            BOB,
            &[("depth", "1"), ("content-type", "application/xml")],
            props,
        )
        .await;
    let xml = home.text();
    assert!(
        xml.contains("/remote.php/dav/addressbooks/users/bob/contacts_shared_by_alice/"),
        "{xml}"
    );
    assert!(
        xml.contains("<d:displayname>Contacts (alice display)</d:displayname>")
            && xml.contains("<oc:read-only>1</oc:read-only>"),
        "{xml}"
    );
    assert!(xml.contains(
        "<oc:owner-principal>/remote.php/dav/principals/users/alice/</oc:owner-principal>"
    ));
    let shared = format!("{BOB}contacts_shared_by_alice/");
    let listing = harness
        .send_as(
            "bob",
            &secret,
            "PROPFIND",
            &shared,
            &[("depth", "1"), ("content-type", "application/xml")],
            "",
        )
        .await
        .text();
    assert!(listing.contains("open.vcf"), "{listing}");
    let denied = harness
        .send_as(
            "bob",
            &secret,
            "PUT",
            &format!("{shared}new.vcf"),
            &[("content-type", "text/vcard")],
            card("new", "Ada"),
        )
        .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(
        harness
            .send_as(
                "bob",
                &secret,
                "DELETE",
                &format!("{shared}open.vcf"),
                &[],
                ""
            )
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let query = r#"<c:addressbook-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:carddav"><d:prop><d:getetag/><c:address-data/></d:prop></c:addressbook-query>"#;
    let found = harness
        .send_as(
            "bob",
            &secret,
            "REPORT",
            &shared,
            &[("depth", "1"), ("content-type", "application/xml")],
            query,
        )
        .await
        .text();
    assert!(found.contains("UID:open"), "{found}");
    let foreign = harness
        .send_as(
            "bob",
            &secret,
            "PROPFIND",
            &format!("{BOB}contacts_shared_by_mallory/"),
            &[("depth", "0")],
            "",
        )
        .await;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);

    collections
        .share_with_user(harness.user.id, "contacts", bob.id, Role::Edit)
        .await
        .unwrap();
    let created = harness
        .send_as(
            "bob",
            &secret,
            "PUT",
            &format!("{shared}new.vcf"),
            &[("content-type", "text/vcard")],
            card("new", "Ada"),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    assert_eq!(
        harness
            .send("GET", &format!("{BOOK}contacts/new.vcf"), &[], "")
            .await
            .status,
        StatusCode::OK,
        "it lives in the owner's address book"
    );
    let left = harness
        .send_as("bob", &secret, "DELETE", &shared, &[], "")
        .await;
    assert_eq!(left.status, StatusCode::NO_CONTENT);
    assert_eq!(
        harness
            .send_as("bob", &secret, "GET", &format!("{shared}open.vcf"), &[], "")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        harness
            .send("GET", &format!("{BOOK}contacts/open.vcf"), &[], "")
            .await
            .status,
        StatusCode::OK,
        "the owner keeps everything"
    );
}
