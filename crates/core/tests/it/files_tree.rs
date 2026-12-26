use crate::common::*;
use acloud_base::Error;
use acloud_core::testing::filing::{Condition, Put};
use acloud_core::testing::history;
use bytes::Bytes;
use sqlx::PgPool;

fn world_clone(w: &World) -> World {
    World {
        cloud: w.cloud.clone(),
        db: w.db.clone(),
        _dir: tempfile::tempdir().unwrap(),
    }
}

#[sqlx::test]
async fn every_change_gives_new_etags_and_sizes_up_to_the_root(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let a = dir(&w, ann, root, "a").await.node.id;
    let b = dir(&w, ann, a, "b").await.node.id;
    let before = (
        etag(&w, ann, root).await,
        etag(&w, ann, a).await,
        etag(&w, ann, b).await,
    );

    let f = file(&w, ann, b, "f.txt", "hello").await;
    assert_ne!(etag(&w, ann, root).await, before.0);
    assert_ne!(etag(&w, ann, a).await, before.1);
    assert_ne!(etag(&w, ann, b).await, before.2);
    for id in [root, a, b] {
        assert_eq!(size(&w, ann, id).await, 5);
    }

    let mid = etag(&w, ann, root).await;
    file(&w, ann, b, "f.txt", "hello world").await;
    assert_ne!(etag(&w, ann, root).await, mid);
    assert_eq!(size(&w, ann, root).await, 11);

    w.cloud.files().trash(ann, f.node.id).await.unwrap();
    for id in [root, a, b] {
        assert_eq!(size(&w, ann, id).await, 0);
    }
    let usage = w.cloud.files().usage(ann).await.unwrap();
    assert_eq!((usage.used, usage.trashed), (0, 11));

    let trashed_etag = etag(&w, ann, root).await;
    w.cloud.files().restore(ann, f.node.id).await.unwrap();
    assert_ne!(etag(&w, ann, root).await, trashed_etag);
    assert_eq!(size(&w, ann, root).await, 11);
}

#[sqlx::test]
async fn resolve_walks_nested_paths_and_ignores_trashed_nodes(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let a = dir(&w, ann, root, "a").await.node.id;
    let f = file(&w, ann, a, "f.txt", "x").await;
    let found = w
        .cloud
        .files()
        .resolve(ann, &path(&["a", "f.txt"]))
        .await
        .unwrap();
    assert_eq!(found.node.id, f.node.id);
    assert_eq!(
        w.cloud.files().resolve(ann, &[]).await.unwrap().node.id,
        root
    );
    assert!(matches!(
        w.cloud.files().resolve(ann, &path(&["a", "nope"])).await,
        Err(Error::NotFound)
    ));
    w.cloud.files().trash(ann, a).await.unwrap();
    assert!(matches!(
        w.cloud.files().resolve(ann, &path(&["a", "f.txt"])).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn trashed_folder_hides_children_from_recent_starred_and_search(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let a = dir(&w, ann, root, "reports").await.node.id;
    let f = file(&w, ann, a, "budget.txt", "x").await;
    w.cloud
        .files()
        .set_starred(ann, f.node.id, true)
        .await
        .unwrap();
    assert_eq!(w.cloud.files().recent(ann, 10).await.unwrap().len(), 1);
    assert_eq!(w.cloud.files().starred(ann).await.unwrap().len(), 1);
    assert_eq!(
        w.cloud
            .files()
            .search(ann, "budget", 10)
            .await
            .unwrap()
            .len(),
        1
    );
    w.cloud.files().trash(ann, a).await.unwrap();
    assert!(w.cloud.files().recent(ann, 10).await.unwrap().is_empty());
    assert!(w.cloud.files().starred(ann).await.unwrap().is_empty());
    assert!(
        w.cloud
            .files()
            .search(ann, "budget", 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn search_is_case_insensitive_substring_and_escapes_wildcards(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    file(&w, ann, root, "Holiday Photos.zip", "x").await;
    file(&w, ann, root, "100%_done.txt", "x").await;
    file(&w, ann, root, "1000 done.txt", "x").await;
    assert_eq!(
        w.cloud
            .files()
            .search(ann, "liday pho", 10)
            .await
            .unwrap()
            .len(),
        1
    );
    let literal = w.cloud.files().search(ann, "0%_d", 10).await.unwrap();
    assert_eq!(literal.len(), 1);
    assert_eq!(literal[0].name, "100%_done.txt");
    assert!(w.cloud.files().search(ann, "%", 10).await.unwrap().len() == 1);
}

#[sqlx::test]
async fn put_honours_conditions_versions_and_directory_targets(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let first = file(&w, ann, root, "f.txt", "one").await;
    let blob = |body: &'static str| {
        let w = &w;
        async move {
            w.cloud
                .blobs
                .store(
                    futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(body))]),
                    None,
                    (),
                )
                .await
                .unwrap()
                .0
        }
    };
    let put = |blob, condition| Put {
        parent_id: root,
        name: "f.txt".to_owned(),
        blob,
        mtime: Some(5),
        condition,
        checksum: None,
    };
    let exists = w
        .cloud
        .files()
        .put(ann, put(blob("two").await, Condition::MustNotExist))
        .await;
    assert!(matches!(exists, Err(Error::AlreadyExists(_))));
    let stale = w
        .cloud
        .files()
        .put(
            ann,
            put(blob("two").await, Condition::EtagIs("nope".into())),
        )
        .await;
    assert!(matches!(stale, Err(Error::Changed)));
    let ok = w
        .cloud
        .files()
        .put(
            ann,
            put(
                blob("two").await,
                Condition::EtagIs(first.node.etag.clone()),
            ),
        )
        .await
        .unwrap();
    assert!(!ok.is_created);
    assert_eq!(ok.entry.node.id, first.node.id);
    assert_eq!(ok.entry.node.mtime, 5);
    assert_eq!(
        history::versions(&w.cloud, ann, first.node.id)
            .await
            .unwrap()
            .len(),
        1
    );
    file(&w, ann, root, "f.txt", "two").await;
    assert_eq!(
        history::versions(&w.cloud, ann, first.node.id)
            .await
            .unwrap()
            .len(),
        1
    );
    for index in 0..25 {
        file(&w, ann, root, "f.txt", &format!("v{index}")).await;
    }
    let versions = history::versions(&w.cloud, ann, first.node.id)
        .await
        .unwrap();
    assert_eq!(versions.len(), 20);
    let restored = w
        .cloud
        .files()
        .restore_version(ann, versions[3].id)
        .await
        .unwrap();
    assert_eq!(restored.node.content().unwrap(), versions[3].blob);
    let folder = dir(&w, ann, root, "folder").await;
    let on_dir = put(blob("x").await, Condition::None);
    let on_dir = Put {
        name: folder.name,
        ..on_dir
    };
    assert!(matches!(
        w.cloud.files().put(ann, on_dir).await,
        Err(Error::Invalid { .. })
    ));
}

#[sqlx::test]
async fn superseded_blobs_reach_dead_blobs_and_sweeping_respects_age_and_references(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let f = file(&w, ann, root, "f.txt", "kept").await;
    let kept = f.node.content().unwrap().to_owned();
    for index in 0..22 {
        file(&w, ann, root, "f.txt", &format!("rev{index}")).await;
    }
    let dead: i64 = sqlx::query_scalar("SELECT count(*) FROM dead_blobs")
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert!(dead >= 2);
    assert_eq!(w.cloud.blobs.sweep().await.unwrap(), 0);
    sqlx::query("UPDATE dead_blobs SET dead_since = 0")
        .execute(&w.db)
        .await
        .unwrap();
    assert_eq!(w.cloud.blobs.sweep().await.unwrap(), 0);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    let dead_blobs: Vec<String> = sqlx::query_scalar("SELECT blob FROM dead_blobs")
        .fetch_all(&w.db)
        .await
        .unwrap();
    for blob in &dead_blobs {
        let file = std::fs::File::options()
            .write(true)
            .open(w.cloud.blobs.local(blob).await.unwrap())
            .unwrap();
        file.set_modified(old).unwrap();
    }
    let swept = w.cloud.blobs.sweep().await.unwrap();
    assert!(swept >= 2);
    assert!(w.cloud.blobs.local(&kept).await.is_ok() || dead_blobs.contains(&kept));
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM dead_blobs")
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(left, 0);
    let current = w
        .cloud
        .files()
        .find(ann, f.node.id)
        .await
        .unwrap()
        .node
        .content()
        .unwrap()
        .to_owned();
    assert!(w.cloud.blobs.local(&current).await.is_ok());
}

#[sqlx::test]
async fn quota_counts_used_plus_trash_and_blocks_oversized_writes(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    sqlx::query("UPDATE users SET quota_bytes = 10 WHERE id = $1")
        .bind(ann)
        .execute(&w.db)
        .await
        .unwrap();
    let root = root_id(&w, ann).await;
    let f = file(&w, ann, root, "a.txt", "123456").await;
    assert_eq!(
        w.cloud.files().upload_limit(ann, root).await.unwrap(),
        Some(4)
    );
    assert!(matches!(
        try_file(&w, ann, root, "b.txt", "12345").await,
        Err(Error::QuotaExceeded)
    ));
    w.cloud.files().trash(ann, f.node.id).await.unwrap();
    assert!(matches!(
        try_file(&w, ann, root, "b.txt", "12345").await,
        Err(Error::QuotaExceeded)
    ));
    w.cloud.files().purge(ann, f.node.id).await.unwrap();
    try_file(&w, ann, root, "b.txt", "1234567890")
        .await
        .unwrap();
    let dead: i64 = sqlx::query_scalar("SELECT count(*) FROM dead_blobs")
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert!(dead >= 2);
}

#[sqlx::test]
async fn concurrent_puts_into_one_parent_keep_sizes_exact(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let mut tasks = Vec::new();
    for index in 0..16 {
        let w2 = world_clone(&w);
        tasks.push(tokio::spawn(async move {
            try_file(&w2, ann, root, &format!("f{index}.txt"), "1234")
                .await
                .map(|_| ())
        }));
    }
    for task in tasks {
        task.await.unwrap().unwrap();
    }
    assert_eq!(size(&w, ann, root).await, 64);
    assert_eq!(w.cloud.files().children(ann, root).await.unwrap().len(), 16);
}
