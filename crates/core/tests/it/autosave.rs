use crate::common::*;
use acloud_core::testing::history;
use acloud_files::{Draft, Permissions};
use bytes::Bytes;
use sqlx::PgPool;

const RUNNING: Draft = Draft {
    is_checkpoint: false,
    window_seconds: 900,
};

async fn autosave(w: &World, person: i64, node: i64, body: &str) -> String {
    let stream =
        futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(body.to_owned()))]);
    let blob = w.cloud.blobs.store(stream, None, ()).await.unwrap().0;
    let hash = blob.hash.clone();
    let etag = w.cloud.files().find(person, node).await.unwrap().node.etag;
    w.cloud
        .files()
        .save_node(person, node, blob, &etag, Some(RUNNING))
        .await
        .unwrap();
    hash
}

async fn versions(w: &World, person: i64, node: i64) -> usize {
    history::versions(&w.cloud, person, node)
        .await
        .unwrap()
        .len()
}

async fn updates(w: &World, node: i64) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM file_activity WHERE node_id = $1 AND kind = 'updated'")
        .bind(node)
        .fetch_one(&w.db)
        .await
        .unwrap()
}

async fn clean_up(w: &World, hashes: &[String]) {
    sqlx::query("UPDATE dead_blobs SET dead_since = 0")
        .execute(&w.db)
        .await
        .unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    for hash in hashes {
        if let Ok(path) = w.cloud.blobs.local(hash).await
            && let Ok(file) = std::fs::File::options().write(true).open(path)
        {
            file.set_modified(old).unwrap();
        }
    }
    w.cloud.blobs.sweep().await.unwrap();
}

async fn still_stored(w: &World, hashes: &[String]) -> usize {
    let mut stored = 0;
    for hash in hashes {
        if w.cloud.blobs.local(hash).await.is_ok() {
            stored += 1;
        }
    }
    stored
}

#[sqlx::test]
async fn a_hundred_autosaves_leave_one_version_and_nothing_of_what_they_replaced(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    share_with(&w, ann, docs, bob, Permissions::EDITOR).await;
    let id = file(&w, ann, docs, "a.docx", "before 0").await.node.id;

    let mut written = vec![autosave(&w, ann, id, "typing 000").await];
    let used = w.cloud.files().usage(ann).await.unwrap();
    for number in 1..100 {
        written.push(autosave(&w, ann, id, &format!("typing {number:03}")).await);
    }
    assert_eq!(versions(&w, ann, id).await, 1);
    assert_eq!(updates(&w, id).await, 1);
    assert_eq!(w.cloud.files().usage(ann).await.unwrap(), used);

    clean_up(&w, &written).await;
    assert_eq!(still_stored(&w, &written).await, 1);

    autosave(&w, bob, id, "by bob").await;
    assert_eq!(versions(&w, ann, id).await, 2);

    autosave(&w, ann, id, "back again").await;
    assert_eq!(versions(&w, ann, id).await, 3);
    sqlx::query("UPDATE nodes SET draft_at = draft_at - 901 WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    autosave(&w, ann, id, "a quarter of an hour later").await;
    assert_eq!(versions(&w, ann, id).await, 4);
    assert_eq!(updates(&w, id).await, 4);
}
