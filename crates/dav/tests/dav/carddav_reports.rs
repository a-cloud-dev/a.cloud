use axum::http::StatusCode;
use sqlx::PgPool;

use crate::carddav::{BOOK, card, put};
use crate::common::{Harness, between, count};

#[sqlx::test(migrations = "../core/migrations")]
async fn multiget_returns_what_exists_and_404_for_the_rest(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let base = format!("{BOOK}contacts/");
    put(&harness, &format!("{base}a.vcf"), &card("a", "Ada")).await;
    let body = format!(
        r#"<c:addressbook-multiget xmlns:c="urn:ietf:params:xml:ns:carddav" xmlns:d="DAV:"><d:prop><d:getetag/><c:address-data/></d:prop><d:href>{base}a.vcf</d:href><d:href>{base}missing.vcf</d:href><d:href>/remote.php/dav/addressbooks/users/bob/contacts/a.vcf</d:href></c:addressbook-multiget>"#
    );
    let xml = harness.send("REPORT", &base, &[], body).await.text();
    assert_eq!(count(&xml, "<d:response>"), 3);
    assert!(xml.contains("<card:address-data>") && xml.contains("UID:a"));
    assert_eq!(count(&xml, "404 Not Found"), 2);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn sync_collection_reports_changes_and_deletions_since_a_token(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let base = format!("{BOOK}contacts/");
    let sync = |token: &str| {
        format!(
            r#"<d:sync-collection xmlns:d="DAV:"><d:sync-token>{token}</d:sync-token><d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>"#
        )
    };
    put(&harness, &format!("{base}a.vcf"), &card("a", "Ada")).await;
    put(&harness, &format!("{base}b.vcf"), &card("b", "Ada")).await;
    let first = harness.send("REPORT", &base, &[], sync("")).await.text();
    assert_eq!(count(&first, "<d:response>"), 2);
    let token = between(&first, "<d:sync-token>", "</d:sync-token>").to_owned();
    assert_eq!(token, "http://sabre.io/ns/sync/2");
    harness
        .send("DELETE", &format!("{base}a.vcf"), &[], "")
        .await;
    put(&harness, &format!("{base}b.vcf"), &card("b", "Ada")).await;
    put(&harness, &format!("{base}c.vcf"), &card("c", "Ada")).await;
    let delta = harness
        .send("REPORT", &base, &[], sync(&token))
        .await
        .text();
    assert_eq!(count(&delta, "<d:response>"), 3, "{delta}");
    assert!(delta.contains("a.vcf</d:href><d:status>HTTP/1.1 404 Not Found"));
    assert!(delta.contains("b.vcf") && delta.contains("c.vcf"));
    assert!(delta.contains("<d:sync-token>http://sabre.io/ns/sync/5</d:sync-token>"));
    let invalid = harness
        .send("REPORT", &base, &[], sync("http://other/9"))
        .await;
    assert_eq!(invalid.status, StatusCode::FORBIDDEN);
    assert!(invalid.text().contains("valid-sync-token"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn address_books_can_be_searched(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let base = format!("{BOOK}contacts/");
    for (uid, name) in [("ada", "Ada Lovelace"), ("grace", "Grace Hopper")] {
        let reply = put(&harness, &format!("{base}{uid}.vcf"), &card(uid, name)).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text());
    }
    let query = r#"<c:addressbook-query xmlns:c="urn:ietf:params:xml:ns:carddav" xmlns:d="DAV:"><d:prop><d:getetag/><c:address-data/></d:prop><c:filter><c:prop-filter name="EMAIL"><c:text-match match-type="contains">GRACE@</c:text-match></c:prop-filter></c:filter></c:addressbook-query>"#;
    let found = harness.send("REPORT", &base, &[], query).await.text();
    assert_eq!(count(&found, "<d:response>"), 1);
    assert!(found.contains("grace.vcf") && found.contains("<card:address-data>BEGIN:VCARD"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn other_users_cannot_reach_an_address_book(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (_, secret) = harness.second_user("bob").await;
    let data = card("secret", "Ada");
    put(&harness, &format!("{BOOK}contacts/s.vcf"), &data).await;
    for path in [
        format!("{BOOK}contacts/s.vcf"),
        format!("{BOOK}contacts/"),
        BOOK.to_owned(),
    ] {
        let reply = harness.send_as("bob", &secret, "GET", &path, &[], "").await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{path}");
    }
    let write = harness
        .send_as(
            "bob",
            &secret,
            "PUT",
            &format!("{BOOK}contacts/x.vcf"),
            &[],
            data.clone(),
        )
        .await;
    assert_eq!(write.status, StatusCode::NOT_FOUND);
    let own = "/remote.php/dav/addressbooks/users/bob/contacts/s.vcf";
    assert_eq!(
        harness
            .send_as("bob", &secret, "GET", own, &[], "")
            .await
            .status,
        StatusCode::NOT_FOUND,
        "his own address book is empty"
    );
    let mine = harness.send_as("bob", &secret, "PUT", own, &[], data).await;
    assert_eq!(mine.status, StatusCode::CREATED);
    assert!(
        harness
            .send("GET", &format!("{BOOK}contacts/s.vcf"), &[], "")
            .await
            .text()
            .contains("UID:secret")
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn contacts_can_be_copied_and_moved_between_the_address_books_of_one_person(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let mk = r#"<d:mkcol xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav"><d:set><d:prop><d:resourcetype><d:collection/><card:addressbook/></d:resourcetype></d:prop></d:set></d:mkcol>"#;
    harness
        .send("MKCOL", &format!("{BOOK}work/"), &[], mk)
        .await;
    let from = format!("{BOOK}contacts/a.vcf");
    put(&harness, &from, &card("a", "Ada")).await;
    let dest = |name: &str| format!("{BOOK}work/{name}");
    let copy = harness
        .send("COPY", &from, &[("destination", &dest("a.vcf"))], "")
        .await;
    assert_eq!(copy.status, StatusCode::CREATED, "{}", copy.text());
    assert!(copy.header("etag").starts_with('"'));
    assert_eq!(
        harness.send("GET", &from, &[], "").await.status,
        StatusCode::OK
    );
    let again = harness
        .send(
            "COPY",
            &from,
            &[("destination", &dest("a.vcf")), ("overwrite", "F")],
            "",
        )
        .await;
    assert_eq!(again.status, StatusCode::PRECONDITION_FAILED);
    let replaced = harness
        .send("COPY", &from, &[("destination", &dest("a.vcf"))], "")
        .await;
    assert_eq!(replaced.status, StatusCode::NO_CONTENT);
    let moved = harness
        .send(
            "MOVE",
            &dest("a.vcf"),
            &[("destination", &dest("b.vcf"))],
            "",
        )
        .await;
    assert_eq!(moved.status, StatusCode::CREATED);
    assert_eq!(
        harness.send("GET", &dest("a.vcf"), &[], "").await.status,
        StatusCode::NOT_FOUND
    );
    assert!(
        harness
            .send("GET", &dest("b.vcf"), &[], "")
            .await
            .text()
            .contains("UID:a")
    );
    let (_, secret) = harness.second_user("bob").await;
    let theft = harness
        .send_as(
            "bob",
            &secret,
            "COPY",
            &from,
            &[(
                "destination",
                "/remote.php/dav/addressbooks/users/bob/contacts/a.vcf",
            )],
            "",
        )
        .await;
    assert_eq!(theft.status, StatusCode::NOT_FOUND);
    let foreign = harness
        .send(
            "COPY",
            &from,
            &[(
                "destination",
                "/remote.php/dav/addressbooks/users/bob/contacts/a.vcf",
            )],
            "",
        )
        .await;
    assert_eq!(foreign.status, StatusCode::FORBIDDEN);
}
