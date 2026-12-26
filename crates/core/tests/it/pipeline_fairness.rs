use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::common::*;
use bytes::Bytes;
use futures_util::StreamExt;
use sqlx::PgPool;
use tokio::task::JoinSet;

const BLOB_BYTES: usize = 4 * 1024 * 1024;
const READERS: usize = 300;
const NEWCOMER_PATIENCE_CHUNKS: usize = 1500;
const GUARD: Duration = Duration::from_secs(60);

async fn stored_blob(w: &World) -> String {
    let body = Bytes::from(vec![7_u8; BLOB_BYTES]);
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(body)]);

    w.cloud
        .files
        .blobs()
        .store(stream, None, ())
        .await
        .expect("store")
        .0
        .hash
}

async fn first_chunk_after(w: &World, hash: &str) -> Duration {
    let started = Instant::now();
    let mut stream = w
        .cloud
        .files
        .blobs()
        .read(hash, 0..BLOB_BYTES as u64)
        .await
        .expect("read");
    let chunk = stream.next().await.expect("a chunk").expect("readable");
    assert!(!chunk.is_empty());

    started.elapsed()
}

#[sqlx::test]
async fn slow_readers_that_keep_moving_do_not_starve_a_newcomer(db: PgPool) {
    let w = world(db);
    let hash = stored_blob(&w).await;
    let consumed = Arc::new(AtomicUsize::new(0));
    let mut readers = JoinSet::new();
    for _ in 0..READERS {
        let (cloud, hash, consumed) = (w.cloud.clone(), hash.clone(), Arc::clone(&consumed));
        readers.spawn(async move {
            let mut stream = cloud
                .files
                .blobs()
                .read(&hash, 0..BLOB_BYTES as u64)
                .await
                .expect("read");
            while stream.next().await.is_some() {
                consumed.fetch_add(1, Ordering::Relaxed);
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
        });
    }
    tokio::time::sleep(Duration::from_millis(500)).await;

    let before = consumed.load(Ordering::Relaxed);
    let waited = first_chunk_after(&w, &hash).await;
    let meanwhile = consumed.load(Ordering::Relaxed) - before;
    readers.abort_all();

    assert!(waited < GUARD, "the newcomer waited {waited:?}");
    assert!(
        meanwhile < NEWCOMER_PATIENCE_CHUNKS,
        "{meanwhile} chunks went to others before the newcomer got one"
    );
}

#[sqlx::test]
async fn readers_that_stop_reading_give_their_budget_back_within_seconds(db: PgPool) {
    let w = world(db);
    let hash = stored_blob(&w).await;
    let mut parked = Vec::new();
    for _ in 0..(READERS * 2) {
        let mut stream = w
            .cloud
            .files
            .blobs()
            .read(&hash, 0..BLOB_BYTES as u64)
            .await
            .expect("read");
        let _ = tokio::time::timeout(Duration::from_millis(50), stream.next()).await;
        parked.push(stream);
    }

    let waited = first_chunk_after(&w, &hash).await;
    drop(parked);

    assert!(waited < GUARD, "the newcomer waited {waited:?}");
}
