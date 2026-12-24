use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, count};

pub(crate) const BOOK: &str = "/remote.php/dav/addressbooks/users/alice/";

pub(crate) fn card(uid: &str, name: &str) -> String {
    format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:{name}\r\nEMAIL:{uid}@example.org\r\nEND:VCARD\r\n"
    )
}

pub(crate) async fn put(harness: &Harness, path: &str, body: &str) -> crate::common::Reply {
    harness
        .send(
            "PUT",
            path,
            &[("content-type", "text/vcard")],
            body.to_owned(),
        )
        .await
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_well_known_url_redirects_to_the_dav_root(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness
        .send_with(None, "PROPFIND", "/.well-known/carddav", &[], "")
        .await;
    assert_eq!(reply.status, StatusCode::MOVED_PERMANENTLY);
    assert_eq!(reply.header("location"), "/remote.php/dav/");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_client_can_discover_the_home_and_the_default_address_book(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let query = r#"<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:card="urn:ietf:params:xml:ns:carddav"><d:prop><c:calendar-home-set/><card:addressbook-home-set/></d:prop></d:propfind>"#;
    let reply = harness
        .propfind("/remote.php/dav/principals/users/alice/", "0", query)
        .await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS);
    let xml = reply.text();
    assert!(
        xml.contains(
            "<card:addressbook-home-set><d:href>/remote.php/dav/addressbooks/users/alice/</d:href>"
        ),
        "{xml}"
    );
    assert!(!xml.contains("/calendars/"), "{xml}");
    let props = r#"<d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/"><d:prop><d:resourcetype/><d:displayname/><cs:getctag/><d:sync-token/><d:supported-report-set/><d:current-user-privilege-set/><d:owner/></d:prop></d:propfind>"#;
    let books = harness.propfind(BOOK, "1", props).await.text();
    assert_eq!(count(&books, "<d:response>"), 2, "{books}");
    assert!(books.contains("<d:href>/remote.php/dav/addressbooks/users/alice/contacts/</d:href>"));
    assert!(books.contains("<cs:getctag>http://sabre.io/ns/sync/0</cs:getctag>"));
    assert!(books.contains("<card:addressbook/>") && books.contains("card:addressbook-query"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn contacts_are_stored_served_listed_and_guarded_by_etags(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let path = format!("{BOOK}contacts/one.vcf");
    let data = card("one", "Ada");
    let created = put(&harness, &path, &data).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let etag = created.header("etag").to_owned();
    assert!(etag.starts_with('"'));
    let served = harness.send("GET", &path, &[], "").await;
    assert_eq!(served.text(), data);
    assert_eq!(served.header("content-type"), "text/vcard; charset=utf-8");
    assert_eq!(served.header("etag"), etag);
    let stale = harness
        .send("PUT", &path, &[("if-match", "\"stale\"")], data.clone())
        .await;
    assert_eq!(stale.status, StatusCode::PRECONDITION_FAILED);
    let fresh = harness
        .send("PUT", &path, &[("if-none-match", "*")], data.clone())
        .await;
    assert_eq!(fresh.status, StatusCode::PRECONDITION_FAILED);
    let newer = card("one", "Grace");
    let updated = harness
        .send("PUT", &path, &[("if-match", &etag)], newer)
        .await;
    assert_eq!(updated.status, StatusCode::NO_CONTENT);
    assert_ne!(updated.header("etag"), etag);
    let listing = harness
        .propfind(&format!("{BOOK}contacts/"), "1", "")
        .await
        .text();
    assert_eq!(count(&listing, "<d:response>"), 2);
    assert!(
        listing
            .contains("<d:href>/remote.php/dav/addressbooks/users/alice/contacts/one.vcf</d:href>")
    );
    assert!(listing.contains(&format!(
        "<d:getetag>{}</d:getetag>",
        updated.header("etag")
    )));
    let gone = harness
        .send("DELETE", &path, &[("if-match", "\"stale\"")], "")
        .await;
    assert_eq!(gone.status, StatusCode::PRECONDITION_FAILED);
    let removed = harness
        .send("DELETE", &path, &[("if-match", updated.header("etag"))], "")
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);
    assert_eq!(
        harness.send("GET", &path, &[], "").await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn bad_contacts_and_clashing_uids_are_refused(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let base = format!("{BOOK}contacts/");
    let data = card("same", "Ada");
    assert_eq!(
        put(&harness, &format!("{base}a.vcf"), &data).await.status,
        StatusCode::CREATED
    );
    let clash = put(&harness, &format!("{base}b.vcf"), &data).await;
    assert_eq!(clash.status, StatusCode::CONFLICT);
    assert!(clash.text().contains("no-uid-conflict"));
    assert_eq!(
        put(&harness, &format!("{base}c.vcf"), "not a contact")
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    let nameless = "BEGIN:VCARD\r\nEND:VCARD\r\n";
    assert_eq!(
        put(&harness, &format!("{base}d.vcf"), nameless)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    let huge = card("huge", &"a".repeat(1_400_000));
    assert_eq!(
        put(&harness, &format!("{base}huge.vcf"), &huge)
            .await
            .status,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    assert_eq!(
        put(&harness, &format!("{BOOK}nowhere/x.vcf"), &data)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn address_books_can_be_created_changed_and_removed(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let team = format!("{BOOK}team/");
    let mk = r#"<d:mkcol xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav"><d:set><d:prop><d:resourcetype><d:collection/><card:addressbook/></d:resourcetype><d:displayname>Team</d:displayname></d:prop></d:set></d:mkcol>"#;
    let created = harness.send("MKCOL", &team, &[], mk).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let again = harness.send("MKCOL", &team, &[], mk).await;
    assert_eq!(again.status, StatusCode::METHOD_NOT_ALLOWED);
    let props = r#"<d:propfind xmlns:d="DAV:"><d:prop><d:displayname/></d:prop></d:propfind>"#;
    let listed = harness.propfind(&team, "0", props).await.text();
    assert!(listed.contains("<d:displayname>Team</d:displayname>"));
    let patch = r#"<d:propertyupdate xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:carddav"><d:set><d:prop><d:displayname>Crew</d:displayname><c:addressbook-description>All hands</c:addressbook-description></d:prop></d:set></d:propertyupdate>"#;
    let changed = harness.send("PROPPATCH", &team, &[], patch).await;
    assert!(changed.text().contains("200 OK"), "{}", changed.text());
    let after = harness.propfind(&team, "0", props).await.text();
    assert!(after.contains("<d:displayname>Crew</d:displayname>"));
    let forbidden = patch.replace(
        "<c:addressbook-description>All hands</c:addressbook-description>",
        "<d:getetag>x</d:getetag>",
    );
    let refused = harness.send("PROPPATCH", &team, &[], forbidden).await;
    assert!(refused.text().contains("403 Forbidden") && refused.text().contains("424"));
    for (method, path, expected) in [
        ("DELETE", "team/", StatusCode::NO_CONTENT),
        ("DELETE", "contacts/", StatusCode::FORBIDDEN),
        ("MKCOL", "plain/", StatusCode::FORBIDDEN),
        ("MKCALENDAR", "x/", StatusCode::METHOD_NOT_ALLOWED),
    ] {
        let reply = harness
            .send(method, &format!("{BOOK}{path}"), &[], "")
            .await;
        assert_eq!(reply.status, expected, "{method} {path}");
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_ctag_and_sync_token_move_with_every_change(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let ctag_query = r#"<d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/"><d:prop><cs:getctag/></d:prop></d:propfind>"#;
    let mut seen = vec![
        harness
            .propfind(&format!("{BOOK}contacts/"), "0", ctag_query)
            .await
            .text(),
    ];
    for name in ["a", "b"] {
        put(
            &harness,
            &format!("{BOOK}contacts/{name}.vcf"),
            &card(name, "Ada"),
        )
        .await;
        seen.push(
            harness
                .propfind(&format!("{BOOK}contacts/"), "0", ctag_query)
                .await
                .text(),
        );
    }
    harness
        .send("DELETE", &format!("{BOOK}contacts/a.vcf"), &[], "")
        .await;
    seen.push(
        harness
            .propfind(&format!("{BOOK}contacts/"), "0", ctag_query)
            .await
            .text(),
    );
    for window in seen.windows(2) {
        assert_ne!(window[0], window[1]);
    }
    assert!(seen[3].contains("sync/3"));
}
