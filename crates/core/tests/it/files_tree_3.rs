use crate::common::*;
use acloud_base::audit;
use bytes::Bytes;
use sqlx::PgPool;

#[sqlx::test]
async fn sweeping_while_the_same_content_is_stored_never_loses_the_file(db: PgPool) {
    let w = world(db);
    let blobs = &w.cloud.blobs;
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

#[sqlx::test]
async fn destroying_what_lies_in_the_bin_leaves_a_row_in_the_trail(db: sqlx::PgPool) {
    let w = crate::common::world(db);
    let ann = crate::common::user(&w, "ann").await;
    let root = crate::common::root_id(&w, ann).await;
    let files = w.cloud.files();
    let one = crate::common::file(&w, ann, root, "one.txt", "1").await;
    let two = crate::common::file(&w, ann, root, "two.txt", "2").await;
    files.trash(ann, one.node.id).await.unwrap();
    files.purge(ann, one.node.id).await.unwrap();
    files.trash(ann, two.node.id).await.unwrap();
    files.empty_trash(ann).await.unwrap();
    files.empty_trash(ann).await.unwrap();

    let mut connection = w.cloud.base.connection().await.unwrap();
    let csv = audit::export(&mut connection, &audit::Filter::default())
        .await
        .unwrap();
    let written = String::from_utf8(csv).unwrap();

    assert_eq!(
        written.matches("ann,file.purge,ok,file,").count(),
        1,
        "{written}"
    );
    assert!(written.contains("one.txt"), "{written}");
    assert_eq!(
        written.matches("ann,file.trash_empty,ok").count(),
        1,
        "{written}"
    );
}
