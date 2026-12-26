use crate::common::*;
use acloud_base::Error;
use acloud_core::testing::filing::{Put, Target};
use acloud_core::testing::history;
use acloud_files::Permissions;
use bytes::Bytes;
use sqlx::PgPool;

#[sqlx::test]
async fn relocate_renames_moves_overwrites_and_refuses_cycles_root_and_bad_names(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let a = dir(&w, ann, root, "a").await.node.id;
    let b = dir(&w, ann, a, "b").await.node.id;
    let f = file(&w, ann, b, "f.txt", "abc").await;
    let target = |parent_id, name: &str, is_overwrite| Target {
        parent_id,
        name: name.to_owned(),
        is_overwrite,
    };
    assert!(matches!(
        w.cloud
            .files()
            .relocate(ann, a, target(b, "a", false))
            .await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        w.cloud
            .files()
            .relocate(ann, a, target(a, "a2", false))
            .await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        w.cloud
            .files()
            .relocate(ann, root, target(a, "x", false))
            .await,
        Err(Error::Forbidden)
    ));
    for bad in ["", "..", "x/y", "x\\y", "bad\u{7}"] {
        assert!(matches!(
            w.cloud
                .files()
                .relocate(ann, f.node.id, target(root, bad, false))
                .await,
            Err(Error::Invalid { .. })
        ));
    }
    let moved = w
        .cloud
        .files()
        .relocate(ann, f.node.id, target(root, "g.md", false))
        .await
        .unwrap();
    assert!(moved.is_created);
    assert_eq!(moved.entry.node.mime, "text/markdown");
    assert_eq!(size(&w, ann, b).await, 0);
    assert_eq!(size(&w, ann, root).await, 3);
    let other = file(&w, ann, a, "h.md", "zz").await;
    let clash = w
        .cloud
        .files()
        .relocate(ann, other.node.id, target(root, "g.md", false))
        .await;
    assert!(matches!(clash, Err(Error::AlreadyExists(_))));
    let replaced = w
        .cloud
        .files()
        .relocate(ann, other.node.id, target(root, "g.md", true))
        .await
        .unwrap();
    assert!(!replaced.is_created);
    assert_eq!(w.cloud.files().trashed(ann).await.unwrap().len(), 1);
    assert_eq!(size(&w, ann, root).await, 2);
    let copy = w
        .cloud
        .files()
        .copy(ann, a, target(root, "a-copy", false))
        .await
        .unwrap();
    assert_eq!(copy.entry.node.size, 0);
    let copied_file = file(&w, ann, b, "n.txt", "four").await;
    let again = w
        .cloud
        .files()
        .copy(ann, a, target(root, "a-copy2", false))
        .await
        .unwrap();
    assert_eq!(again.entry.node.size, 4);
    assert_ne!(again.entry.node.id, a);
    let inside = w
        .cloud
        .files()
        .resolve(ann, &path(&["a-copy2", "b", "n.txt"]))
        .await
        .unwrap();
    assert_ne!(inside.node.id, copied_file.node.id);
    assert_eq!(
        inside.node.content().unwrap(),
        copied_file.node.content().unwrap()
    );
}

#[sqlx::test]
async fn restore_goes_to_a_reachable_parent_or_root_and_avoids_name_clashes(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let a = dir(&w, ann, root, "a").await.node.id;
    let f = file(&w, ann, a, "f.txt", "1").await;
    w.cloud.files().trash(ann, f.node.id).await.unwrap();
    file(&w, ann, a, "f.txt", "2").await;
    let back = w.cloud.files().restore(ann, f.node.id).await.unwrap();
    assert_eq!(back.node.parent_id, Some(a));
    assert_eq!(back.name, "f.txt (restored)");
    w.cloud.files().trash(ann, back.node.id).await.unwrap();
    w.cloud.files().trash(ann, a).await.unwrap();
    let rooted = w.cloud.files().restore(ann, back.node.id).await.unwrap();
    assert_eq!(rooted.node.parent_id, Some(root));
    assert!(matches!(
        w.cloud.files().purge(ann, rooted.node.id).await,
        Err(Error::NotFound)
    ));
    w.cloud.files().empty_trash(ann).await.unwrap();
    assert!(w.cloud.files().trashed(ann).await.unwrap().is_empty());
}

#[sqlx::test]
async fn paths_and_crumbs_and_children_are_consistent(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let a = dir(&w, ann, root, "a").await.node.id;
    let b = dir(&w, ann, a, "b").await.node.id;
    let crumbs = w.cloud.files().crumbs(ann, b).await.unwrap();
    let names: Vec<_> = crumbs.iter().map(|crumb| crumb.name.as_str()).collect();
    assert_eq!(names, ["", "a", "b"]);
    assert!(matches!(
        w.cloud.files().children(ann, 999_999).await,
        Err(Error::NotFound)
    ));
    assert!(w.cloud.files().children(ann, b).await.unwrap().is_empty());
    assert_eq!(
        Permissions::ALL,
        w.cloud.files().find(ann, b).await.unwrap().permissions
    );
}

#[sqlx::test]
async fn set_mtime_needs_update_and_changes_etags_up_to_the_root(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let root = root_id(&w, ann).await;
    let a = dir(&w, ann, root, "a").await.node.id;
    let f = file(&w, ann, a, "f.txt", "x").await.node.id;
    share_with(&w, ann, a, bob, Permissions::READ).await;
    assert!(matches!(
        w.cloud.files().set_mtime(bob, f, 5).await,
        Err(Error::Forbidden)
    ));
    let (before_root, before_file) = (etag(&w, ann, root).await, etag(&w, ann, f).await);
    let entry = w.cloud.files().set_mtime(ann, f, 1234).await.unwrap();
    assert_eq!(entry.node.mtime, 1234);
    assert_ne!(entry.node.etag, before_file);
    assert_ne!(etag(&w, ann, root).await, before_root);
    assert!(matches!(
        w.cloud.files().set_mtime(ann, 999_999, 5).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn checksums_are_validated_replaced_cleared_copied_and_restored(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let store = |body: &'static str| {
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
    let with = |blob, checksum: Option<&str>| Put {
        checksum: checksum.map(str::to_owned),
        ..Put::new(root, "f.txt", blob)
    };
    for bad in [
        "SHA1",
        "sha1:abcd",
        "SHA1:xyz",
        "SHA1:",
        ":ab",
        &format!("SHA1:{}", "a".repeat(129)),
    ] {
        let result = w
            .cloud
            .files()
            .put(ann, with(store("one").await, Some(bad)))
            .await;
        assert!(matches!(result, Err(Error::Invalid { .. })), "{bad}");
    }
    let first = w
        .cloud
        .files()
        .put(ann, with(store("one").await, Some("SHA1:ab12")))
        .await
        .unwrap()
        .entry;
    assert_eq!(first.node.checksum.as_deref(), Some("SHA1:ab12"));
    let same = w
        .cloud
        .files()
        .put(ann, with(store("one").await, None))
        .await
        .unwrap()
        .entry;
    assert_eq!(same.node.checksum.as_deref(), Some("SHA1:ab12"));
    let changed = w
        .cloud
        .files()
        .put(ann, with(store("two").await, None))
        .await
        .unwrap()
        .entry;
    assert_eq!(changed.node.checksum, None);
    let copy = w
        .cloud
        .files()
        .copy(
            ann,
            first.node.id,
            Target {
                parent_id: root,
                name: "g.txt".into(),
                is_overwrite: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(copy.entry.node.checksum, None);
    let third = w
        .cloud
        .files()
        .put(ann, with(store("three").await, Some("MD5:ff")))
        .await
        .unwrap()
        .entry;
    let copy = w
        .cloud
        .files()
        .copy(
            ann,
            third.node.id,
            Target {
                parent_id: root,
                name: "h.txt".into(),
                is_overwrite: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(copy.entry.node.checksum.as_deref(), Some("MD5:ff"));
    let versions = history::versions(&w.cloud, ann, first.node.id)
        .await
        .unwrap();
    let old = versions
        .iter()
        .find(|version| version.size == 3 && version.blob == first.node.content().unwrap())
        .unwrap();
    let restored = w.cloud.files().restore_version(ann, old.id).await.unwrap();
    assert_eq!(restored.node.checksum.as_deref(), Some("SHA1:ab12"));
    let back = history::versions(&w.cloud, ann, first.node.id)
        .await
        .unwrap();
    assert!(back.iter().any(|version| version.size == 5));
}

#[sqlx::test]
async fn stored_blobs_are_registered_and_an_upload_in_flight_survives_the_sweep(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let blobs = &w.cloud.blobs;
    let stream =
        || futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("same content"))]);
    let orphan = blobs.store(stream(), None, ()).await.unwrap().0;
    let registered: i64 = sqlx::query_scalar("SELECT count(*) FROM dead_blobs WHERE blob = $1")
        .bind(&orphan.hash)
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(registered, 1);
    assert_eq!(w.cloud.blobs.sweep().await.unwrap(), 0);
    assert!(blobs.local(&orphan.hash).await.is_ok());

    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    sqlx::query("UPDATE dead_blobs SET dead_since = 0")
        .execute(&w.db)
        .await
        .unwrap();
    std::fs::File::options()
        .write(true)
        .open(blobs.local(&orphan.hash).await.unwrap())
        .unwrap()
        .set_modified(long_ago)
        .unwrap();

    let again = blobs.store(stream(), None, ()).await.unwrap().0;
    assert_eq!(again.hash, orphan.hash);
    assert_eq!(w.cloud.blobs.sweep().await.unwrap(), 0);
    let put = w
        .cloud
        .files()
        .put(ann, Put::new(root, "f.txt", again))
        .await
        .unwrap();
    let kept = put.entry.node.content().unwrap().to_owned();
    assert!(blobs.local(&kept).await.is_ok());

    let lonely = blobs
        .store(
            futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from("never used"))]),
            None,
            (),
        )
        .await
        .unwrap()
        .0;
    sqlx::query("UPDATE dead_blobs SET dead_since = 0")
        .execute(&w.db)
        .await
        .unwrap();
    std::fs::File::options()
        .write(true)
        .open(blobs.local(&lonely.hash).await.unwrap())
        .unwrap()
        .set_modified(long_ago)
        .unwrap();
    assert_eq!(w.cloud.blobs.sweep().await.unwrap(), 1);
    assert!(blobs.local(&lonely.hash).await.is_err());
    assert!(blobs.local(&kept).await.is_ok());
}
