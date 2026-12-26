use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, between, count, files};

const ALL_PROPS: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns" xmlns:nc="http://nextcloud.org/ns" xmlns:ocs="http://open-collaboration-services.org/ns"><d:prop>
<d:resourcetype/><d:getcontentlength/><d:getcontenttype/><d:getetag/><d:getlastmodified/><d:creationdate/><d:displayname/>
<d:quota-used-bytes/><d:quota-available-bytes/><oc:id/><oc:fileid/><oc:permissions/><oc:size/><oc:favorite/><oc:owner-id/>
<oc:owner-display-name/><oc:share-types/><oc:checksums/><nc:has-preview/><nc:mount-type/><nc:is-encrypted/><nc:creation_time/>
<nc:upload_time/><nc:contained-folder-count/><nc:contained-file-count/><ocs:share-permissions/><oc:unheard-of/></d:prop></d:propfind>"#;

#[sqlx::test(migrations = "../core/migrations")]
async fn root_listing_reports_requested_properties(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a%20b%26c.txt", "hello").await;
    harness
        .send("MKCOL", &files("%C3%9Cn%C3%AF"), &[], "")
        .await;
    let reply = harness
        .propfind("/remote.php/dav/files/alice/", "1", ALL_PROPS)
        .await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS);
    let xml = reply.text();
    assert_eq!(count(&xml, "<d:response>"), 3);
    assert!(xml.contains("<d:href>/remote.php/dav/files/alice/</d:href>"));
    assert!(xml.contains("<d:href>/remote.php/dav/files/alice/a%20b%26c.txt</d:href>"));
    assert!(xml.contains("<d:href>/remote.php/dav/files/alice/%C3%9Cn%C3%AF/</d:href>"));
    assert!(xml.contains("<d:displayname>a b&amp;c.txt</d:displayname>"));
    assert!(xml.contains("<d:getcontentlength>5</d:getcontentlength>"));
    assert!(xml.contains("<d:quota-available-bytes>-3</d:quota-available-bytes>"));
    assert!(xml.contains("<oc:owner-id>alice</oc:owner-id>"));
    assert!(xml.contains("<oc:favorite>0</oc:favorite>"));
    assert!(xml.contains(
        "<unheard-of xmlns=\"http://owncloud.org/ns\"/></d:prop><d:status>HTTP/1.1 404 Not Found"
    ));
    assert!(xml.contains("<nc:contained-file-count>1</nc:contained-file-count>"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn file_properties_have_the_nextcloud_shapes(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let put = harness.put("f.txt", "hello").await;
    let file_id = put.header("oc-fileid").to_owned();
    let reply = harness.propfind(&files("f.txt"), "0", ALL_PROPS).await;
    let xml = reply.text();
    let instance = acloud_nextcloud::dav::instance_id(&harness.cloud)
        .await
        .unwrap();
    assert!(file_id.ends_with(&instance) && file_id.len() == 8 + instance.len());
    assert!(xml.contains(&format!("<oc:id>{file_id}</oc:id>")));
    assert!(
        xml.split("<d:propstat>")
            .last()
            .unwrap_or_default()
            .contains("<oc:checksums/>")
    );
    assert!(xml.contains("<d:resourcetype/>"));
    assert!(xml.contains("<d:getcontenttype>text/plain</d:getcontenttype>"));
    assert!(
        xml.contains("<oc:permissions>RGDNVW</oc:permissions>") || xml.contains("<oc:permissions>"),
        "{xml}"
    );
    let etag = put.header("etag").to_owned();
    assert!(xml.contains(&format!("<d:getetag>{etag}</d:getetag>")));
    let modified = between(&xml, "<d:getlastmodified>", "</d:getlastmodified>");
    assert!(
        modified.ends_with(" GMT") && modified.len() == 29,
        "{modified}"
    );
    assert!(between(&xml, "<d:creationdate>", "</d:creationdate>").ends_with("+00:00"));
    assert!(
        xml.contains("<d:quota-used-bytes/>")
            || xml.contains("quota-used-bytes/></d:prop><d:status>HTTP/1.1 404")
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn missing_depth_and_infinity_are_refused(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness
        .send("PROPFIND", &files(""), &[("depth", "infinity")], "")
        .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert!(reply.text().contains("<d:propfind-finite-depth/>"));
    assert!(
        reply
            .text()
            .contains("<s:exception>Sabre\\DAV\\Exception\\Forbidden</s:exception>")
    );
    let reply = harness.send("PROPFIND", &files(""), &[], "").await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn empty_body_returns_the_default_set(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("f.txt", "x").await;
    let reply = harness.propfind(&files("f.txt"), "0", "").await;
    let xml = reply.text();
    for tag in [
        "d:getetag",
        "d:getlastmodified",
        "d:getcontentlength",
        "oc:fileid",
        "oc:permissions",
        "oc:size",
    ] {
        assert!(xml.contains(&format!("<{tag}>")), "{tag} missing in {xml}");
    }
    assert!(!xml.contains("HTTP/1.1 404"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn prefer_minimal_drops_the_404_section(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let body =
        r#"<d:propfind xmlns:d="DAV:"><d:prop><d:getetag/><d:nothing/></d:prop></d:propfind>"#;
    let reply = harness
        .send(
            "PROPFIND",
            &files(""),
            &[("depth", "0"), ("prefer", "return=minimal")],
            body,
        )
        .await;
    assert!(!reply.text().contains("HTTP/1.1 404"));
    assert_eq!(reply.header("preference-applied"), "return=minimal");
    let reply = harness
        .send("PROPFIND", &files(""), &[("depth", "0")], body)
        .await;
    assert!(reply.text().contains("404 Not Found"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn propname_lists_names_without_values(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness
        .propfind(
            &files(""),
            "0",
            r#"<d:propfind xmlns:d="DAV:"><d:propname/></d:propfind>"#,
        )
        .await;
    let xml = reply.text();
    assert!(xml.contains("<d:getetag/>") && xml.contains("<oc:fileid/>"));
    assert!(!xml.contains("<d:getetag>"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn malformed_and_hostile_bodies_are_rejected(pool: PgPool) {
    let harness = Harness::new(pool).await;
    for body in [
        "<d:propfind",
        "<!DOCTYPE x [<!ENTITY a \"b\">]><d:propfind xmlns:d=\"DAV:\"/>",
        "<other/>",
    ] {
        let reply = harness.propfind(&files(""), "0", body).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{body}");
        assert!(reply.text().contains("BadRequest"));
    }
    let huge = format!(
        "<d:propfind xmlns:d=\"DAV:\"><!--{}--></d:propfind>",
        "x".repeat(1_100_000)
    );
    let reply = harness.propfind(&files(""), "0", &huge).await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn missing_paths_answer_404_with_a_sabre_body(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness.propfind(&files("nope"), "0", "").await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert!(
        reply
            .text()
            .contains("<s:exception>Sabre\\DAV\\Exception\\NotFound</s:exception>")
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn legacy_endpoint_uses_its_own_hrefs(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("old.txt", "x").await;
    let reply = harness.propfind("/remote.php/webdav/", "1", "").await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS);
    assert!(
        reply
            .text()
            .contains("<d:href>/remote.php/webdav/old.txt</d:href>")
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn dav_root_and_principal_answer_minimally(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let reply = harness.propfind("/remote.php/dav/", "0", "").await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS);
    assert!(reply.text().contains(
        "<d:current-user-principal><d:href>/remote.php/dav/principals/users/alice/</d:href>"
    ));
    let reply = harness
        .propfind("/remote.php/dav/principals/users/alice/", "0", "")
        .await;
    let xml = reply.text();
    assert!(xml.contains("<d:principal/>"));
    assert!(xml.contains("<d:displayname>alice display</d:displayname>"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn favorites_are_listed_by_report_and_set_by_proppatch(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.send("MKCOL", &files("dir"), &[], "").await;
    harness.put("dir/fav.txt", "x").await;
    harness.put("other.txt", "x").await;
    let patch = r#"<d:propertyupdate xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:set><d:prop><oc:favorite>1</oc:favorite></d:prop></d:set></d:propertyupdate>"#;
    let reply = harness
        .send("PROPPATCH", &files("dir/fav.txt"), &[], patch)
        .await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS);
    assert!(reply.text().contains("HTTP/1.1 200 OK"));
    let report = r#"<oc:filter-files xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><oc:filter-rules><oc:favorite>1</oc:favorite></oc:filter-rules><d:prop><d:getetag/><oc:favorite/></d:prop></oc:filter-files>"#;
    let reply = harness.send("REPORT", &files(""), &[], report).await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS);
    let xml = reply.text();
    assert_eq!(count(&xml, "<d:response>"), 1);
    assert!(xml.contains("<d:href>/remote.php/dav/files/alice/dir/fav.txt</d:href>"));
    assert!(xml.contains("<oc:favorite>1</oc:favorite>"));
    let scoped = harness
        .send("REPORT", &files("other.txt"), &[], report)
        .await;
    assert_ne!(scoped.status, StatusCode::MULTI_STATUS);
    let unset = patch
        .replace("<d:set>", "<d:remove>")
        .replace("</d:set>", "</d:remove>")
        .replace("<oc:favorite>1</oc:favorite>", "<oc:favorite/>");
    let reply = harness
        .send("PROPPATCH", &files("dir/fav.txt"), &[], unset)
        .await;
    assert!(reply.text().contains("HTTP/1.1 204 No Content"));
    let reply = harness.send("REPORT", &files(""), &[], report).await;
    assert_eq!(count(&reply.text(), "<d:response>"), 0);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn report_without_rules_and_unknown_proppatch_are_refused(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("f.txt", "x").await;
    let empty = r#"<oc:filter-files xmlns:oc="http://owncloud.org/ns"><oc:filter-rules/></oc:filter-files>"#;
    assert_eq!(
        harness.send("REPORT", &files(""), &[], empty).await.status,
        StatusCode::BAD_REQUEST
    );
    let patch = r#"<d:propertyupdate xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:set><d:prop><oc:favorite>1</oc:favorite><d:displayname>x</d:displayname></d:prop></d:set></d:propertyupdate>"#;
    let xml = harness
        .send("PROPPATCH", &files("f.txt"), &[], patch)
        .await
        .text();
    assert!(xml.contains("403 Forbidden") && xml.contains("424 Failed Dependency"));
    let after = harness.propfind(&files("f.txt"), "0", r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:prop><oc:favorite/></d:prop></d:propfind>"#).await;
    assert!(after.text().contains("<oc:favorite>0</oc:favorite>"));
    assert_eq!(
        harness.send("SEARCH", &files(""), &[], "").await.status,
        StatusCode::BAD_REQUEST
    );
}
