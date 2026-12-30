use std::time::{Duration, Instant};

use acloud_core::testing::filing::Put;
use axum::http::StatusCode;
use futures_util::stream;
use sqlx::PgPool;

use crate::common::{Harness, count};

const ENTRIES: usize = 1000;
const RUNS: usize = 25;
const ROUNDS: usize = 4;

const KNOWN_ONLY: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:prop><d:resourcetype/><d:getlastmodified/><d:getcontentlength/><d:getetag/><oc:id/><oc:fileid/><oc:permissions/><oc:size/></d:prop></d:propfind>"#;
const DESKTOP_STYLE: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns" xmlns:nc="http://nextcloud.org/ns"><d:prop><d:resourcetype/><d:getlastmodified/><d:getcontentlength/><d:getetag/><d:quota-available-bytes/><d:quota-used-bytes/><oc:size/><oc:id/><oc:fileid/><oc:downloadURL/><oc:dDC/><oc:permissions/><oc:checksums/><nc:is-encrypted/><nc:share-attributes/><oc:share-types/><nc:is-mount-root/></d:prop></d:propfind>"#;
const WITH_LOCKS: &str = r#"<d:propfind xmlns:d="DAV:"><d:prop><d:getetag/><d:lockdiscovery/><d:supportedlock/></d:prop></d:propfind>"#;
const LOCK: &str = r#"<d:lockinfo xmlns:d="DAV:"><d:lockscope><d:exclusive/></d:lockscope><d:locktype><d:write/></d:locktype></d:lockinfo>"#;

async fn median(harness: &Harness, body: &str) -> Duration {
    let mut timings = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let started = Instant::now();
        let reply = harness
            .propfind("/remote.php/dav/files/alice/", "1", body)
            .await;
        timings.push(started.elapsed());
        assert_eq!(reply.status, StatusCode::MULTI_STATUS);
        assert_eq!(count(&reply.text(), "<d:response>"), ENTRIES + 1);
    }
    timings.sort();
    timings[RUNS / 2]
}

#[sqlx::test(migrations = "../core/migrations")]
#[ignore = "a measurement"]
async fn propfind_of_a_thousand_entries_is_fast(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let files = harness.cloud.files();
    let root = files.root(harness.user.id).await.unwrap();
    let chunks = stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from_static(
        b"payload",
    ))]);
    let blob = harness.cloud.blobs.store(chunks, None, ()).await.unwrap().0;
    for index in 0..ENTRIES {
        let name = format!("file number {index:04}.txt");
        files
            .put(harness.user.id, Put::new(root.node.id, name, blob.clone()))
            .await
            .unwrap();
    }
    median(&harness, KNOWN_ONLY).await;
    let mut best = [Duration::MAX; 5];
    for _ in 0..ROUNDS {
        let bodies = [KNOWN_ONLY, DESKTOP_STYLE, "", WITH_LOCKS];
        for (slot, body) in bodies.iter().enumerate() {
            best[slot] = best[slot].min(median(&harness, body).await);
        }
        harness
            .send(
                "LOCK",
                &crate::common::files("file%20number%200007.txt"),
                &[],
                LOCK,
            )
            .await;
        best[4] = best[4].min(median(&harness, WITH_LOCKS).await);
        acloud_core::testing::locks::sweep(&harness.cloud)
            .await
            .unwrap();
    }
    let [known, desktop, allprop, unlocked, locked] = best;
    eprintln!(
        "PROPFIND depth 1 of {ENTRIES} entries, best of {ROUNDS} medians: known props only {known:?}, desktop style {desktop:?}, allprop {allprop:?}, lockdiscovery {unlocked:?}, lockdiscovery with a lock {locked:?}"
    );
    for timing in [known, desktop, allprop, unlocked, locked] {
        assert!(timing < Duration::from_millis(400), "median {timing:?}");
    }
}
