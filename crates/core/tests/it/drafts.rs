use crate::common::*;
use acloud_core::files::{Permissions, Put, Session};
use acloud_core::testing::history;
use bytes::Bytes;
use sqlx::PgPool;

const WINDOW: i64 = 900;

async fn save(
    w: &World,
    user: i64,
    parent: i64,
    name: &str,
    body: &str,
    is_checkpoint: bool,
    window: i64,
) -> i64 {
    let stream =
        futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(body.to_owned()))]);
    let blob = w
        .cloud
        .files
        .blobs()
        .store(stream, None, ())
        .await
        .unwrap()
        .0;
    let session = Session {
        is_checkpoint,
        window_seconds: window,
    };
    let written = w
        .cloud
        .files
        .put_session(user, Put::new(parent, name, blob), session)
        .await
        .unwrap();
    written.entry.node.id
}

async fn version_count(w: &World, user: i64, node: i64) -> usize {
    history::versions(&w.cloud, user, node).await.unwrap().len()
}

#[sqlx::test]
async fn autosaves_of_one_person_replace_their_running_version_and_checkpoints_start_a_new_one(
    db: PgPool,
) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let created = file(&w, ann, root, "doc.docx", "before the session").await;
    let id = created.node.id;
    assert_eq!(version_count(&w, ann, id).await, 0);

    save(&w, ann, root, "doc.docx", "first change", true, WINDOW).await;
    assert_eq!(
        version_count(&w, ann, id).await,
        1,
        "the version from before the session is kept"
    );

    for text in ["typing 1", "typing 2", "typing 3"] {
        save(&w, ann, root, "doc.docx", text, false, WINDOW).await;
    }
    assert_eq!(
        version_count(&w, ann, id).await,
        1,
        "autosaves replace the running version"
    );

    save(&w, ann, root, "doc.docx", "ten minutes later", true, WINDOW).await;
    assert_eq!(
        version_count(&w, ann, id).await,
        2,
        "a checkpoint starts a new version"
    );
    let versions = history::versions(&w.cloud, ann, id).await.unwrap();
    let oldest = versions.last().unwrap();
    assert_eq!(
        oldest.size,
        "before the session".len() as i64,
        "the pre-session version is never replaced"
    );
    let newest = &versions[0];
    assert_eq!(
        newest.size,
        "typing 3".len() as i64,
        "the checkpoint kept what the running version ended with"
    );
}

#[sqlx::test]
async fn a_running_version_is_never_replaced_by_somebody_else(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    share_with(&w, ann, docs, bob, Permissions::EDITOR).await;
    let id = file(&w, ann, docs, "sheet.xlsx", "start").await.node.id;

    save(&w, ann, docs, "sheet.xlsx", "ann 1", false, WINDOW).await;
    assert_eq!(version_count(&w, ann, id).await, 1);
    save(&w, bob, docs, "sheet.xlsx", "bob 1", false, WINDOW).await;
    assert_eq!(
        version_count(&w, ann, id).await,
        2,
        "bob does not replace ann's work"
    );
    save(&w, bob, docs, "sheet.xlsx", "bob 2", false, WINDOW).await;
    assert_eq!(version_count(&w, ann, id).await, 2, "bob replaces his own");
    save(&w, ann, docs, "sheet.xlsx", "ann 2", false, WINDOW).await;
    assert_eq!(
        version_count(&w, ann, id).await,
        3,
        "and ann does not replace bob's"
    );
    let found = w.cloud.files.find(ann, id).await.unwrap();
    assert_eq!(found.node.modified_by, Some(ann));
}

#[sqlx::test]
async fn an_expired_window_and_other_writers_end_the_running_version(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let id = file(&w, ann, root, "a.docx", "0").await.node.id;
    save(&w, ann, root, "a.docx", "1", false, WINDOW).await;
    save(&w, ann, root, "a.docx", "2", false, -1).await;
    assert_eq!(
        version_count(&w, ann, id).await,
        2,
        "after the window a new version starts"
    );

    save(&w, ann, root, "a.docx", "3", false, WINDOW).await;
    assert_eq!(version_count(&w, ann, id).await, 2);
    file(&w, ann, root, "a.docx", "sync client wrote this").await;
    assert_eq!(
        version_count(&w, ann, id).await,
        3,
        "an ordinary write keeps its version"
    );
    save(&w, ann, root, "a.docx", "4", false, WINDOW).await;
    assert_eq!(
        version_count(&w, ann, id).await,
        4,
        "an ordinary write ends the running version"
    );
}

#[sqlx::test]
async fn replaced_content_is_released_for_the_sweep_and_restoring_ends_the_running_version(
    db: PgPool,
) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let id = file(&w, ann, root, "b.docx", "zero").await.node.id;
    save(&w, ann, root, "b.docx", "one", false, WINDOW).await;
    let replaced = w
        .cloud
        .files
        .find(ann, id)
        .await
        .unwrap()
        .node
        .content()
        .unwrap()
        .to_owned();
    save(&w, ann, root, "b.docx", "two", false, WINDOW).await;
    let current = w
        .cloud
        .files
        .find(ann, id)
        .await
        .unwrap()
        .node
        .content()
        .unwrap()
        .to_owned();
    sqlx::query("UPDATE dead_blobs SET dead_since = 0")
        .execute(&w.db)
        .await
        .unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    for hash in [&replaced, &current] {
        let file = std::fs::File::options()
            .write(true)
            .open(w.cloud.files.blobs().local(hash).await.unwrap())
            .unwrap();
        file.set_modified(old).unwrap();
    }
    w.cloud.blobs.sweep().await.unwrap();
    assert!(
        w.cloud.files.blobs().local(&replaced).await.is_err(),
        "the replaced content is swept"
    );
    assert!(w.cloud.files.blobs().local(&current).await.is_ok());

    let versions = history::versions(&w.cloud, ann, id).await.unwrap();
    w.cloud
        .files
        .restore_version(ann, versions[0].id)
        .await
        .unwrap();
    save(&w, ann, root, "b.docx", "three", false, WINDOW).await;
    assert_eq!(
        version_count(&w, ann, id).await,
        2,
        "restoring is explicit, the next autosave does not replace it"
    );
}

#[sqlx::test]
async fn a_lock_held_by_somebody_else_blocks_session_saves(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    share_with(&w, ann, docs, bob, Permissions::EDITOR).await;
    let id = file(&w, ann, docs, "c.docx", "x").await.node.id;
    let lock = acloud_files::locks::NewLock {
        node_id: id,
        is_exclusive: true,
        is_infinite: false,
        owner_info: "dav",
        timeout: 600,
    };
    acloud_core::testing::locks::lock(&w.cloud, ann, &lock)
        .await
        .unwrap();
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("y"))]);
    let blob = w
        .cloud
        .files
        .blobs()
        .store(stream, None, ())
        .await
        .unwrap()
        .0;
    let session = Session {
        is_checkpoint: false,
        window_seconds: WINDOW,
    };
    let refused = w
        .cloud
        .files
        .put_session(bob, Put::new(docs, "c.docx", blob), session)
        .await;
    assert!(matches!(refused, Err(acloud_base::Error::Locked)));
}
