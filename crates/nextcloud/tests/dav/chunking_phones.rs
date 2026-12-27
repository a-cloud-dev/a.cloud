use axum::body::Body;
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, Reply, between, files};

const ANDROID_LIST: &str = r#"<D:propfind xmlns:D="DAV:"><D:prop><D:getcontenttype/><D:resourcetype/><D:getcontentlength/></D:prop></D:propfind>"#;
const TARGET: &str = "https://cloud.test/remote.php/dav/files/alice/%C3%9Cber%20uns.mov";
const ALL: [(&str, &str); 2] = [("destination", TARGET), ("oc-total-length", "12")];

fn upload(path: &str) -> String {
    format!("/remote.php/dav/uploads/alice/0cc175b9c0f1b6a831c399e269772661{path}")
}

async fn stored(harness: &Harness) -> Vec<(String, u64)> {
    let listed = harness.propfind(&upload(""), "1", ANDROID_LIST).await;
    assert_eq!(listed.status, StatusCode::MULTI_STATUS, "{}", listed.text());
    let xml = listed.text();
    xml.split("<d:response>")
        .skip(1)
        .filter(|one| !one.contains("<d:collection/>"))
        .filter_map(|one| {
            let name = between(one, "<d:href>", "</d:href>").rsplit('/').next()?;
            let is_chunk = name.len() <= 6 && name.bytes().all(|byte| byte.is_ascii_digit());
            let size = between(one, "<d:getcontentlength>", "</d:getcontentlength>");
            is_chunk
                .then(|| size.parse().ok())
                .flatten()
                .map(|size| (name.to_owned(), size))
        })
        .collect()
}

async fn chunk(harness: &Harness, name: &str, body: impl Into<Body>) -> StatusCode {
    let sent = harness.send("PUT", &upload(name), &ALL, body).await;
    sent.status
}

async fn assemble(harness: &Harness, more: &[(&str, &str)]) -> Reply {
    let headers = [&ALL[..], more].concat();
    harness.send("MOVE", &upload("/.file"), &headers, "").await
}

fn broken_off() -> Body {
    let parts = [
        Ok("EE"),
        Err(std::io::Error::from(std::io::ErrorKind::ConnectionReset)),
    ];
    Body::from_stream(futures_util::stream::iter(parts))
}

#[sqlx::test(migrations = "../core/migrations")]
async fn android_goes_on_after_the_chunks_that_arrived_whole(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let made = harness.send("MKCOL", &upload(""), &ALL[..1], "").await;
    assert_eq!(made.status, StatusCode::CREATED);
    assert_eq!(stored(&harness).await, []);
    assert_eq!(
        chunk(&harness, "/000001", "AAAAA").await,
        StatusCode::CREATED
    );
    assert!(!chunk(&harness, "/000002", broken_off()).await.is_success());

    let again = harness.send("MKCOL", &upload(""), &ALL[..1], "").await;
    assert_eq!(again.status, StatusCode::METHOD_NOT_ALLOWED);
    let arrived = stored(&harness).await;
    assert_eq!(arrived.iter().map(|(_, size)| size).sum::<u64>(), 5);
    assert_eq!(arrived.len(), 1);

    assert_eq!(
        chunk(&harness, "/000002", "BBBBB").await,
        StatusCode::CREATED
    );
    assert_eq!(chunk(&harness, "/000003", "CC").await, StatusCode::CREATED);
    let done = harness
        .send(
            "MOVE",
            &upload("/.file"),
            &[ALL[0], ("overwrite", "T"), ("x-oc-mtime", "1700000000")],
            "",
        )
        .await;
    assert_eq!(done.status, StatusCode::CREATED, "{}", done.text());
    let url = files("%C3%9Cber%20uns.mov");
    assert_eq!(harness.get_text(&url).await, "AAAAABBBBBCC");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn ios_replaces_only_the_version_it_knows(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let known = harness.put("%C3%9Cber%20uns.mov", "old").await;
    let etag = known.header("etag").to_owned();
    let missing = harness.propfind(&upload(""), "0", "").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    let made = harness.send("MKCOL", &upload(""), &ALL, "").await;
    assert_eq!(made.status, StatusCode::CREATED);
    for (name, body) in [("/1", "AAAAA"), ("/2", "BBBBBBB")] {
        assert_eq!(chunk(&harness, name, body).await, StatusCode::CREATED);
    }

    let stale = format!("<{TARGET}> ([\"stale\"])");
    let refused = assemble(&harness, &[("if", &stale)]).await;
    assert_eq!(refused.status, StatusCode::PRECONDITION_FAILED);
    assert_eq!(stored(&harness).await.len(), 2);

    let current = format!("<{TARGET}> ([{etag}])");
    let times = [
        ("if", current.as_str()),
        ("x-oc-mtime", "1700000000.25"),
        ("x-oc-ctime", "1700000000.25"),
    ];
    let done = assemble(&harness, &times).await;
    assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.text());
    assert_eq!(done.header("oc-fileid"), known.header("oc-fileid"));
    assert_ne!(done.header("oc-etag"), etag);
    let url = files("%C3%9Cber%20uns.mov");
    assert_eq!(harness.get_text(&url).await, "AAAAABBBBBBB");
}
