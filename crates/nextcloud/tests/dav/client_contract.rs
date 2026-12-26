use acloud_core::users::UserUpdate;
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, between, count, files};

const SHA1_ABC: &str = "SHA1:a9993e364706816aba3e25717850c26c9cd0d89d";
const CHECKSUM_PROPS: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:prop><oc:checksums/></d:prop></d:propfind>"#;

#[sqlx::test(migrations = "../core/migrations")]
async fn checksums_are_stored_served_and_unknown_ones_ignored(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let put = harness
        .send("PUT", &files("a.txt"), &[("oc-checksum", SHA1_ABC)], "abc")
        .await;
    assert_eq!(put.status, StatusCode::CREATED);
    let listing = harness.propfind(&files("a.txt"), "0", CHECKSUM_PROPS).await;
    assert!(listing.text().contains(&format!(
        "<oc:checksums><oc:checksum>{SHA1_ABC}</oc:checksum></oc:checksums>"
    )));
    let get = harness.send("GET", &files("a.txt"), &[], "").await;
    assert_eq!(get.header("oc-checksum"), SHA1_ABC);
    let odd = harness
        .send(
            "PUT",
            &files("b.txt"),
            &[("oc-checksum", "SHA512:abcd")],
            "abc",
        )
        .await;
    assert_eq!(odd.status, StatusCode::CREATED);
    assert!(
        harness
            .propfind(&files("b.txt"), "0", CHECKSUM_PROPS)
            .await
            .text()
            .contains("404 Not Found")
    );
    assert_eq!(
        harness
            .send("GET", &files("b.txt"), &[], "")
            .await
            .header("oc-checksum"),
        ""
    );
    let garbage = harness
        .send(
            "PUT",
            &files("c.txt"),
            &[("oc-checksum", "nonsense")],
            "abc",
        )
        .await;
    assert_eq!(garbage.status, StatusCode::CREATED);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn empty_files_upload_with_etag_and_ids(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness.put("empty.txt", "").await;
    assert_eq!(reply.status, StatusCode::CREATED);
    assert!(!reply.header("etag").is_empty() && !reply.header("oc-etag").is_empty());
    assert!(!reply.header("oc-fileid").is_empty());
    assert_eq!(
        harness
            .send("GET", &files("empty.txt"), &[], "")
            .await
            .bytes
            .len(),
        0
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn if_header_etags_guard_writes_like_if_match(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let created = harness.put("a.txt", "one").await;
    let url = files("a.txt");
    let stale = harness
        .send(
            "PUT",
            &url,
            &[("if", "<https://cloud.test/x> ([\"stale\"])")],
            "two",
        )
        .await;
    assert_eq!(stale.status, StatusCode::PRECONDITION_FAILED);
    let fresh = format!("([{}])", created.header("etag"));
    let ok = harness.send("PUT", &url, &[("if", &fresh)], "two").await;
    assert_eq!(ok.status, StatusCode::NO_CONTENT);
    let unknown_lock = harness
        .send("PUT", &url, &[("if", "(<opaquelocktoken:abc>)")], "three")
        .await;
    assert_eq!(unknown_lock.status, StatusCode::PRECONDITION_FAILED);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn proppatch_lastmodified_sets_the_mtime(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let patch = |value: &str| {
        format!(
            r#"<d:propertyupdate xmlns:d="DAV:"><d:set><d:prop><d:lastmodified>{value}</d:lastmodified></d:prop></d:set></d:propertyupdate>"#
        )
    };
    let reply = harness
        .send("PROPPATCH", &files("a.txt"), &[], patch("1136214245"))
        .await;
    assert!(reply.text().contains("HTTP/1.1 200 OK"), "{}", reply.text());
    let stat = harness.propfind(&files("a.txt"), "0", "").await;
    assert!(stat.text().contains("Mon, 02 Jan 2006 15:04:05 GMT"));
    let dated = harness
        .send(
            "PROPPATCH",
            &files("a.txt"),
            &[],
            patch("Tue, 14 Nov 2023 22:13:20 GMT"),
        )
        .await;
    assert!(dated.text().contains("200 OK"));
    assert!(
        harness
            .propfind(&files("a.txt"), "0", "")
            .await
            .text()
            .contains("Tue, 14 Nov 2023 22:13:20 GMT")
    );
    let bad = harness
        .send("PROPPATCH", &files("a.txt"), &[], patch("soon"))
        .await;
    assert!(bad.text().contains("403 Forbidden"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn dav_search_finds_by_name_and_favorite(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.send("MKCOL", &files("docs"), &[], "").await;
    harness.put("docs/quarterly-report.txt", "x").await;
    harness.put("notes.txt", "x").await;
    let by_name = r#"<d:searchrequest xmlns:d="DAV:"><d:basicsearch><d:select><d:prop><d:getetag/><d:displayname/></d:prop></d:select>
        <d:from><d:scope><d:href>/files/alice</d:href><d:depth>infinity</d:depth></d:scope></d:from>
        <d:where><d:like><d:prop><d:displayname/></d:prop><d:literal>%report%</d:literal></d:like></d:where>
        <d:limit><d:nresults>20</d:nresults></d:limit></d:basicsearch></d:searchrequest>"#;
    let reply = harness
        .send(
            "SEARCH",
            "/remote.php/dav",
            &[("content-type", "text/xml")],
            by_name,
        )
        .await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS, "{}", reply.text());
    let xml = reply.text();
    assert_eq!(count(&xml, "<d:response>"), 1);
    assert!(xml.contains("<d:href>/remote.php/dav/files/alice/docs/quarterly-report.txt</d:href>"));
    let patch = r#"<d:propertyupdate xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:set><d:prop><oc:favorite>1</oc:favorite></d:prop></d:set></d:propertyupdate>"#;
    harness
        .send("PROPPATCH", &files("notes.txt"), &[], patch)
        .await;
    let favorites = r#"<d:searchrequest xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:basicsearch><d:select><d:prop><d:getetag/></d:prop></d:select>
        <d:where><d:eq><d:prop><oc:favorite/></d:prop><d:literal>yes</d:literal></d:eq></d:where></d:basicsearch></d:searchrequest>"#;
    let reply = harness
        .send("SEARCH", "/remote.php/dav", &[], favorites)
        .await;
    assert!(
        reply
            .text()
            .contains("<d:href>/remote.php/dav/files/alice/notes.txt</d:href>")
    );
    assert_eq!(count(&reply.text(), "<d:response>"), 1);
    let nothing = harness
        .send(
            "SEARCH",
            "/remote.php/dav",
            &[],
            "<d:searchrequest xmlns:d=\"DAV:\"><d:basicsearch/></d:searchrequest>",
        )
        .await;
    assert_eq!(nothing.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn every_entry_has_the_properties_the_desktop_client_requires(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.send("MKCOL", &files("dir"), &[], "").await;
    harness.put("dir/f.txt", "x").await;
    let body = r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns" xmlns:nc="http://nextcloud.org/ns"><d:prop>
        <d:resourcetype/><d:getlastmodified/><d:getcontentlength/><d:getetag/><d:quota-available-bytes/><d:quota-used-bytes/>
        <oc:size/><oc:id/><oc:fileid/><oc:downloadURL/><oc:dDC/><oc:permissions/><oc:checksums/><nc:is-encrypted/>
        <nc:metadata-files-live-photo/><nc:share-attributes/><oc:data-fingerprint/><oc:share-types/><nc:is-mount-root/></d:prop></d:propfind>"#;
    let reply = harness
        .propfind("/remote.php/dav/files/alice/", "1", body)
        .await;
    assert_eq!(
        reply.header("content-type"),
        "application/xml; charset=utf-8"
    );
    let xml = reply.text();
    for response in xml.split("<d:response>").skip(1) {
        for tag in [
            "oc:id",
            "oc:permissions",
            "d:getetag",
            "oc:size",
            "oc:fileid",
        ] {
            assert!(
                response.contains(&format!("<{tag}>")),
                "{tag} missing in {response}"
            );
        }
        assert!(response.contains("<d:status>HTTP/1.1 200 OK</d:status>"));
        assert!(response.contains("<d:status>HTTP/1.1 404 Not Found</d:status>"));
    }
    let hrefs: Vec<&str> = xml
        .split("<d:href>")
        .skip(1)
        .map(|part| between(part, "", "</d:href>"))
        .collect();
    assert!(
        hrefs
            .iter()
            .all(|href| href.starts_with("/remote.php/dav/files/alice/"))
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_failed_final_move_keeps_the_chunks_for_a_retry(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let uploads = "/remote.php/dav/uploads/alice/retry-1";
    let target = "/remote.php/dav/files/alice/big.bin";
    assert_eq!(
        harness
            .send("MKCOL", uploads, &[("destination", target)], "")
            .await
            .status,
        StatusCode::CREATED
    );
    harness
        .send("PUT", &format!("{uploads}/00001"), &[], "AAAAA")
        .await;
    harness
        .send("PUT", &format!("{uploads}/00002"), &[], "BBBBB")
        .await;
    let old = harness.put("big.bin", "old").await;

    let update = |quota| UserUpdate {
        display_name: "alice".to_owned(),
        email: None,
        is_admin: true,
        is_disabled: false,
        quota_bytes: quota,
    };
    harness
        .cloud
        .users
        .update(
            &acloud_core::iam::By::System("test"),
            harness.user.id,
            &update(Some(5)),
        )
        .await
        .unwrap();
    let finish = [("destination", target), ("oc-total-length", "10")];
    let over_quota = harness
        .send("MOVE", &format!("{uploads}/.file"), &finish, "")
        .await;
    assert_eq!(
        over_quota.status,
        StatusCode::INSUFFICIENT_STORAGE,
        "{}",
        over_quota.text()
    );
    harness
        .cloud
        .users
        .update(
            &acloud_core::iam::By::System("test"),
            harness.user.id,
            &update(None),
        )
        .await
        .unwrap();

    let stale = [
        ("destination", target),
        ("oc-total-length", "10"),
        ("if", "([\"stale\"])"),
    ];
    let changed = harness
        .send("MOVE", &format!("{uploads}/.file"), &stale, "")
        .await;
    assert_eq!(changed.status, StatusCode::PRECONDITION_FAILED);

    let listing = harness.propfind(uploads, "1", "").await;
    assert_eq!(count(&listing.text(), "<d:response>"), 4);
    let retry_if = format!("([{}])", old.header("etag"));
    let retry = [
        ("destination", target),
        ("oc-total-length", "10"),
        ("if", retry_if.as_str()),
    ];
    let reply = harness
        .send("MOVE", &format!("{uploads}/.file"), &retry, "")
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    assert_eq!(
        harness.send("GET", &files("big.bin"), &[], "").await.text(),
        "AAAAABBBBB"
    );
    assert_eq!(
        harness.propfind(uploads, "1", "").await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn mkcol_of_an_upload_checks_the_declared_size_against_the_quota(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let update = UserUpdate {
        display_name: "alice".to_owned(),
        email: None,
        is_admin: true,
        is_disabled: false,
        quota_bytes: Some(100),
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
    let headers = [
        ("destination", "/remote.php/dav/files/alice/x.bin"),
        ("oc-total-length", "5000"),
    ];
    let reply = harness
        .send(
            "MKCOL",
            "/remote.php/dav/uploads/alice/too-big",
            &headers,
            "",
        )
        .await;
    assert_eq!(reply.status, StatusCode::INSUFFICIENT_STORAGE);
}
