use acloud_base::{Ctx, Error};
use acloud_files::properties::{Change, Property, change, list};
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, count, files};

const VALUE_BYTES: usize = 60_000;
const PER_FILE: usize = 100;
const FILES_WITH_ROOM: usize = 5;

fn hostile_bodies() -> Vec<(&'static str, String)> {
    let long = "n".repeat(4096);
    let names: String = (0..1000).map(|index| format!("<p{index}/>")).collect();
    let wrapped = |props: &str| {
        [
            (
                "PROPFIND",
                format!(r#"<d:propfind xmlns:d="DAV:"><d:prop>{props}</d:prop></d:propfind>"#),
            ),
            (
                "PROPPATCH",
                format!(
                    r#"<d:propertyupdate xmlns:d="DAV:"><d:set><d:prop>{props}</d:prop></d:set></d:propertyupdate>"#
                ),
            ),
            (
                "REPORT",
                format!(
                    r#"<o:filter-files xmlns:d="DAV:" xmlns:o="http://owncloud.org/ns"><o:filter-rules><o:favorite>1</o:favorite></o:filter-rules><d:prop>{props}</d:prop></o:filter-files>"#
                ),
            ),
            (
                "SEARCH",
                format!(
                    r#"<d:searchrequest xmlns:d="DAV:"><d:basicsearch><d:select><d:prop>{props}</d:prop></d:select><d:where><d:like><d:prop><d:displayname/></d:prop><d:literal>x</d:literal></d:like></d:where></d:basicsearch></d:searchrequest>"#
                ),
            ),
        ]
    };
    let lock = format!(
        r#"<d:lockinfo xmlns:d="DAV:"><d:lockscope><d:exclusive/></d:lockscope><d:owner><x xmlns="{long}"/></d:owner></d:lockinfo>"#
    );
    wrapped(&format!(r#"<p xmlns="{long}"/>"#))
        .into_iter()
        .chain(wrapped(&names))
        .chain([("LOCK", lock)])
        .collect()
}

#[sqlx::test(migrations = "../core/migrations")]
async fn long_namespaces_and_a_thousand_properties_are_refused(pool: PgPool) {
    let harness = Harness::new(pool).await;
    for (method, body) in hostile_bodies() {
        let reply = harness
            .send(method, &files(""), &[("depth", "0")], body)
            .await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{method}");
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_property_asked_for_twice_is_answered_once(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let body = format!(
        r#"<d:propfind xmlns:d="DAV:"><d:prop>{}</d:prop></d:propfind>"#,
        "<d:getetag/>".repeat(1000)
    );
    let reply = harness.propfind(&files(""), "0", &body).await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS);
    assert_eq!(count(&reply.text(), "<d:getetag>"), 1);
}

fn full(value_bytes: usize) -> Vec<Change> {
    (0..PER_FILE)
        .map(|index| {
            Change::Set(Property {
                namespace: "urn:x".to_owned(),
                name: format!("p{index}"),
                value: "v".repeat(value_bytes),
            })
        })
        .collect()
}

async fn node(harness: &Harness, name: &str) -> i64 {
    let path = [name.to_owned()];
    let found = harness.cloud.files().resolve(harness.user.id, &path).await;
    found.unwrap().node.id
}

async fn store(harness: &Harness, name: &str, changes: &[Change]) -> acloud_base::Result<()> {
    let node = node(harness, name).await;
    let mut tx = harness.cloud.base.begin();
    let ctx = Ctx::person(harness.user.id, &harness.cloud.iam);
    change(&mut tx, &ctx, node, changes).await?;
    tx.commit().await
}

async fn stored(harness: &Harness, nodes: &[i64]) -> acloud_base::Result<usize> {
    let mut c = harness.cloud.base.connection().await?;
    let ctx = Ctx::person(harness.user.id, &harness.cloud.iam);
    let found = list(&mut c, &ctx, nodes).await?;
    Ok(found.values().map(Vec::len).sum())
}

async fn copy(harness: &Harness, from: &str, to: &str) {
    let to = files(to);
    let headers = [("destination", to.as_str())];
    let reply = harness.send("COPY", &files(from), &headers, "").await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text());
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_properties_of_a_person_and_of_an_answer_are_bounded_in_bytes(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let mut nodes = Vec::new();
    for index in 0..FILES_WITH_ROOM {
        let name = format!("{index}.txt");
        harness.put(&name, "x").await;
        store(&harness, &name, &full(VALUE_BYTES)).await.unwrap();
        nodes.push(node(&harness, &name).await);
    }
    harness.put("small.txt", "x").await;
    let more = store(&harness, "small.txt", &full(VALUE_BYTES)).await;
    assert!(matches!(more, Err(Error::QuotaExceeded)));
    store(&harness, "small.txt", &full(1)).await.unwrap();

    assert_eq!(stored(&harness, &nodes[..1]).await.unwrap(), PER_FILE);
    let all = stored(&harness, &nodes).await;
    assert!(matches!(all, Err(Error::QuotaExceeded)));
    let listing = harness.propfind(&files(""), "1", "").await;
    assert_eq!(listing.status, StatusCode::INSUFFICIENT_STORAGE);

    copy(&harness, "0.txt", "big-copy.txt").await;
    copy(&harness, "small.txt", "small-copy.txt").await;
    let big = node(&harness, "big-copy.txt").await;
    let small = node(&harness, "small-copy.txt").await;
    assert_eq!(stored(&harness, &[big]).await.unwrap(), 0);
    assert_eq!(stored(&harness, &[small]).await.unwrap(), PER_FILE);
}
