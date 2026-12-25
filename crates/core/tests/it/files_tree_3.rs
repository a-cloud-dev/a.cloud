use crate::common::*;
use bytes::Bytes;
use sqlx::PgPool;

#[sqlx::test]
async fn sweeping_while_the_same_content_is_stored_never_loses_the_file(db: PgPool) {
    let w = world(db);
    let blobs = w.cloud.files.blobs();
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    let seed = blobs
        .store(
            futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("race"))]),
            None,
            (),
        )
        .await
        .unwrap()
        .0;
    for _ in 0..20 {
        sqlx::query("UPDATE dead_blobs SET dead_since = 0")
            .execute(&w.db)
            .await
            .unwrap();
        std::fs::File::options()
            .write(true)
            .open(blobs.local(&seed.hash).await.unwrap())
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
        let sweeper = {
            let blobs = w.cloud.blobs.clone();
            tokio::spawn(async move { blobs.sweep().await })
        };
        let stored = blobs
            .store(
                futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("race"))]),
                None,
                (),
            )
            .await
            .unwrap()
            .0;
        sweeper.await.unwrap().unwrap();
        assert!(blobs.local(&stored.hash).await.is_ok());
    }
}
