use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::StatusCode;
use bytes::Bytes;
use futures_util::StreamExt;
use sqlx::PgPool;

use crate::common::{Harness, files};

const CHUNK: usize = 64 * 1024;
const CHUNKS: usize = 48;

fn counting_body(seen: &Arc<AtomicUsize>) -> Body {
    let seen = Arc::clone(seen);
    let stream = futures_util::stream::iter(0..CHUNKS).map(move |_| {
        seen.fetch_add(1, Ordering::SeqCst);
        Ok::<_, std::io::Error>(Bytes::from(vec![b'x'; CHUNK]))
    });
    Body::from_stream(stream)
}

#[sqlx::test(migrations = "../core/migrations")]
async fn an_oversized_xml_body_is_read_to_the_end_and_answered_with_413(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let seen = Arc::new(AtomicUsize::new(0));
    let reply = harness
        .send(
            "PROPFIND",
            &files(""),
            &[("depth", "0")],
            counting_body(&seen),
        )
        .await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(reply.text().contains("PayloadTooLarge"));
    assert_eq!(
        seen.load(Ordering::SeqCst),
        CHUNKS,
        "the client was not left sending into a closed socket"
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_declared_oversized_body_is_drained_before_the_413(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let seen = Arc::new(AtomicUsize::new(0));
    let length = (CHUNK * CHUNKS).to_string();
    let reply = harness
        .send(
            "PROPPATCH",
            &files(""),
            &[("content-length", &length)],
            counting_body(&seen),
        )
        .await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(seen.load(Ordering::SeqCst), CHUNKS);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn uploads_refused_before_the_body_is_read_still_drain_it(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let seen = Arc::new(AtomicUsize::new(0));
    let reply = harness
        .send(
            "PUT",
            &files("missing/dir/file.bin"),
            &[],
            counting_body(&seen),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(seen.load(Ordering::SeqCst), CHUNKS);

    let seen = Arc::new(AtomicUsize::new(0));
    let reply = harness
        .send(
            "MKCOL",
            &files("with-body"),
            &[("content-length", "100")],
            counting_body(&seen),
        )
        .await;
    assert_eq!(reply.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(seen.load(Ordering::SeqCst), CHUNKS);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_body_just_under_the_limit_is_still_accepted(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let padding = "x".repeat(1_000_000);
    let body = format!(
        r#"<d:propfind xmlns:d="DAV:"><!--{padding}--><d:prop><d:getetag/></d:prop></d:propfind>"#
    );
    let reply = harness.propfind(&files(""), "0", &body).await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS);
}
