use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, Reply};

const PICTURES: &str = r"<d:or>
    <d:like><d:prop><d:getcontenttype/></d:prop><d:literal>image/%</d:literal></d:like>
    <d:like><d:prop><d:getcontenttype/></d:prop><d:literal>video/%</d:literal></d:like>
</d:or>";

fn asked(condition: &str) -> String {
    format!(
        r#"<d:searchrequest xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns" xmlns:nc="http://nextcloud.org/ns">
        <d:basicsearch>
            <d:select><d:prop><d:getetag/></d:prop></d:select>
            <d:from><d:scope><d:href>/files/alice</d:href><d:depth>infinity</d:depth></d:scope></d:from>
            <d:where>{condition}</d:where>
            <d:limit><d:nresults>150</d:nresults></d:limit>
        </d:basicsearch></d:searchrequest>"#
    )
}

async fn search(harness: &Harness, condition: &str) -> Reply {
    let headers = [("content-type", "text/xml")];
    harness
        .send("SEARCH", "/remote.php/dav/", &headers, asked(condition))
        .await
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_search_that_is_not_understood_is_refused_and_never_empty(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("report7.png", "x").await;

    for condition in [
        PICTURES,
        "<d:eq><d:prop><oc:fileid/></d:prop><d:literal>7</d:literal></d:eq>",
        "<d:gt><d:prop><d:getlastmodified/></d:prop><d:literal>2026-01-01T00:00:00Z</d:literal></d:gt>",
    ] {
        let reply = search(&harness, condition).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{}", reply.text());
    }
}
