use crate::common::*;
use acloud_base::Error;
use acloud_core::testing::filing::Target;
use acloud_files::Permissions;
use sqlx::PgPool;
use std::collections::HashSet;
use std::time::{Duration, Instant};

fn target(parent_id: i64, name: &str) -> Target {
    Target {
        parent_id,
        name: name.to_owned(),
        is_overwrite: false,
    }
}

#[sqlx::test]
async fn versions_count_towards_the_quota_and_the_oldest_go_first(db: PgPool) {
    let w = world(db);
    let a = user(&w, "a").await;
    sqlx::query("UPDATE users SET quota_bytes = 2500 WHERE id = $1")
        .bind(a)
        .execute(&w.db)
        .await
        .unwrap();
    let root = root_id(&w, a).await;
    for index in 0..8 {
        file(&w, a, root, "big.bin", &format!("{index:0>1000}")).await;
        let usage = w.cloud.files().usage(a).await.unwrap();
        assert!(
            usage.used + usage.trashed + usage.versions <= 2500,
            "{usage:?}"
        );
    }
    let usage = w.cloud.files().usage(a).await.unwrap();
    assert_eq!(usage.used, 1000);
    assert_eq!(usage.versions, 1000);
    let stored: i64 = sqlx::query_scalar("SELECT COALESCE(sum(size), 0)::bigint FROM versions")
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(stored, usage.versions);
    assert!(matches!(
        try_file(&w, a, root, "huge.bin", &"x".repeat(2600)).await,
        Err(Error::QuotaExceeded)
    ));
    let after = w.cloud.files().usage(a).await.unwrap();
    assert_eq!(after.versions, 1000);
}

#[sqlx::test]
async fn node_limits_cap_creation_and_copies(db: PgPool) {
    let w = world(db);
    let a = user(&w, "a").await;
    sqlx::query("UPDATE users SET max_nodes = 60 WHERE id = $1")
        .bind(a)
        .execute(&w.db)
        .await
        .unwrap();
    let root = root_id(&w, a).await;
    let t = dir(&w, a, root, "t").await.node.id;
    for index in 0..40 {
        dir(&w, a, t, &format!("d{index}")).await;
    }
    w.cloud.files().copy(a, t, target(root, "c0")).await.ok();
    for index in 1..6 {
        let _ = w
            .cloud
            .files()
            .copy(a, t, target(root, &format!("c{index}")))
            .await;
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM nodes WHERE owner_id = $1")
        .bind(a)
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert!(count <= 60, "{count}");
    let counter: i64 = sqlx::query_scalar("SELECT nodes FROM file_counts WHERE owner_id = $1")
        .bind(a)
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(counter, count);
    assert!(matches!(
        w.cloud.files().copy(a, t, target(root, "over")).await,
        Err(Error::QuotaExceeded)
    ));
}

#[sqlx::test]
async fn one_copy_is_capped_at_fifty_thousand_nodes(db: PgPool) {
    let w = world(db);
    let a = user(&w, "a").await;
    let root = root_id(&w, a).await;
    let big = dir(&w, a, root, "big").await.node.id;
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, mime, etag, mtime, created_at) \
         SELECT $1, $2, 'n' || g, TRUE, 'd', 'e', 0, 0 FROM generate_series(1, 50001) g",
    )
    .bind(a)
    .bind(big)
    .execute(&w.db)
    .await
    .unwrap();
    assert!(matches!(
        w.cloud.files().copy(a, big, target(root, "copy")).await,
        Err(Error::Invalid { .. })
    ));
}

#[sqlx::test]
async fn folders_nest_at_most_one_hundred_levels(db: PgPool) {
    let w = world(db);
    let a = user(&w, "a").await;
    let root = root_id(&w, a).await;
    let mut parent = root;
    for _ in 0..100 {
        parent = dir(&w, a, parent, "x").await.node.id;
    }
    assert!(matches!(
        w.cloud.files().create_dir(a, parent, "y").await,
        Err(Error::Invalid { .. })
    ));
    let loose = dir(&w, a, root, "loose").await.node.id;
    dir(&w, a, loose, "inner").await;
    assert!(matches!(
        w.cloud
            .files()
            .relocate(a, loose, target(parent, "loose"))
            .await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        w.cloud
            .files()
            .copy(a, loose, target(parent, "loose"))
            .await,
        Err(Error::Invalid { .. })
    ));
    let shallow = dir(&w, a, root, "shallow").await.node.id;
    w.cloud
        .files()
        .relocate(a, loose, target(shallow, "loose"))
        .await
        .unwrap();
    w.cloud.files().trash(a, loose).await.unwrap();
    assert!(w.cloud.files().restore(a, loose).await.is_ok());
}

#[sqlx::test]
async fn search_over_a_planted_deep_chain_stays_fast_and_bounded(db: PgPool) {
    let w = world(db);
    let a = user(&w, "a").await;
    let root = root_id(&w, a).await;
    let top = dir(&w, a, root, "x").await.node.id;
    sqlx::query(
        "DO $$ DECLARE p bigint := $1; BEGIN FOR i IN 1..3000 LOOP \
         INSERT INTO nodes (owner_id, parent_id, name, is_dir, mime, etag, mtime, created_at) \
         VALUES ($2, p, 'x', TRUE, 'd', 'e', 0, 0) RETURNING id INTO p; END LOOP; END $$"
            .replace("$1", &top.to_string())
            .replace("$2", &a.to_string())
            .as_str(),
    )
    .execute(&w.db)
    .await
    .unwrap();
    let started = Instant::now();
    let hits = w.cloud.files().search(a, "x", 50).await.unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    assert!(hits.len() <= 50);
    assert!(
        hits.iter()
            .all(|hit| hit.node.id == top || hit.node.parent_id.is_some())
    );
}

#[sqlx::test]
async fn deep_trees_can_be_purged(db: PgPool) {
    let w = world(db);
    let a = user(&w, "a").await;
    let root = root_id(&w, a).await;
    let top = dir(&w, a, root, "top").await.node.id;
    sqlx::query(
        "WITH ids AS (SELECT g, nextval(pg_get_serial_sequence('nodes', 'id')) AS id FROM generate_series(1, 5000) g) \
         INSERT INTO nodes (id, owner_id, parent_id, name, is_dir, mime, etag, mtime, created_at) OVERRIDING SYSTEM VALUE \
         SELECT c.id, $1, COALESCE(p.id, $2), 'x', TRUE, 'd', 'e', 0, 0 FROM ids c LEFT JOIN ids p ON p.g = c.g - 1",
    )
    .bind(a)
    .bind(top)
    .execute(&w.db)
    .await
    .unwrap();
    w.cloud.files().trash(a, top).await.unwrap();
    w.cloud.files().purge(a, top).await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT nodes FROM file_counts WHERE owner_id = $1")
        .bind(a)
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(left, 1);
}

#[sqlx::test]
async fn search_folds_case_beyond_ascii_and_names_are_normalised(db: PgPool) {
    let w = world(db);
    let a = user(&w, "a").await;
    let root = root_id(&w, a).await;
    file(&w, a, root, "ÜBER.txt", "x").await;
    file(&w, a, root, "Straße.txt", "x").await;
    assert_eq!(
        w.cloud.files().search(a, "über", 10).await.unwrap().len(),
        1
    );
    assert_eq!(w.cloud.files().search(a, "ÜBE", 10).await.unwrap().len(), 1);
    assert_eq!(
        w.cloud.files().search(a, "straße", 10).await.unwrap().len(),
        1
    );

    let nfc = file(&w, a, root, "caf\u{e9}.txt", "nfc").await;
    let again = try_file(&w, a, root, "cafe\u{301}.txt", "nfd")
        .await
        .unwrap();
    assert!(!again.is_created);
    assert_eq!(again.entry.node.id, nfc.node.id);
    assert_eq!(again.entry.node.name, "caf\u{e9}.txt");
    let found = w
        .cloud
        .files()
        .resolve(a, &path(&["cafe\u{301}.txt"]))
        .await
        .unwrap();
    assert_eq!(found.node.id, nfc.node.id);
    let folder = w
        .cloud
        .files()
        .create_dir(a, root, "re\u{301}sume\u{301}")
        .await
        .unwrap();
    assert_eq!(folder.node.name, "r\u{e9}sum\u{e9}");
    assert_eq!(
        w.cloud
            .files()
            .search(a, "cafe\u{301}", 10)
            .await
            .unwrap()
            .len(),
        1
    );
}

#[sqlx::test]
async fn names_follow_upstream_and_accept_bidi_zero_width_and_trailing_dots(db: PgPool) {
    let w = world(db);
    let a = user(&w, "a").await;
    let root = root_id(&w, a).await;
    for allowed in ["a\u{202e}b.txt", "a\u{200b}b", "name.", "name "] {
        assert!(
            try_file(&w, a, root, allowed, "x").await.is_ok(),
            "{allowed:?}"
        );
    }
    for refused in [" ", "\t", "a\u{7}b"] {
        assert!(matches!(
            try_file(&w, a, root, refused, "x").await,
            Err(Error::Invalid { .. })
        ));
    }
}

#[sqlx::test]
async fn moving_across_owners_leaves_trashed_children_with_the_old_owner(db: PgPool) {
    let w = world(db);
    let (a, b) = (user(&w, "a").await, user(&w, "b").await);
    let (root_a, root_b) = (root_id(&w, a).await, root_id(&w, b).await);
    sqlx::query("UPDATE users SET quota_bytes = 100 WHERE id = $1")
        .bind(b)
        .execute(&w.db)
        .await
        .unwrap();
    let f = dir(&w, a, root_a, "f").await.node.id;
    let sub = dir(&w, a, f, "sub").await.node.id;
    let big = file(&w, a, sub, "big.bin", &"x".repeat(5000)).await.node.id;
    file(&w, a, sub, "small.txt", "ok").await;
    w.cloud.files().trash(a, big).await.unwrap();
    share_with(&w, a, f, b, Permissions::ALL).await;
    let moved = w
        .cloud
        .files()
        .relocate(b, sub, target(root_b, "sub"))
        .await
        .unwrap();
    assert_eq!(moved.entry.node.owner_id, b);
    let usage = w.cloud.files().usage(b).await.unwrap();
    assert_eq!((usage.used, usage.trashed), (2, 0));
    assert!(w.cloud.files().trashed(b).await.unwrap().is_empty());
    let theirs = w.cloud.files().trashed(a).await.unwrap();
    let lie_there: HashSet<i64> = theirs.iter().map(|one| one.node.id).collect();
    assert_eq!(lie_there, HashSet::from([big, sub]));
    assert!(theirs.iter().all(|one| one.node.owner_id == a));
    let restored = w.cloud.files().restore(a, big).await.unwrap();
    assert_eq!(restored.node.parent_id, Some(root_a));
    let counts: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT f.nodes, (SELECT count(*) FROM nodes n WHERE n.owner_id = f.owner_id) FROM file_counts f ORDER BY f.owner_id",
    )
    .fetch_all(&w.db)
    .await
    .unwrap();
    assert!(
        counts.iter().all(|(counter, real)| counter == real),
        "{counts:?}"
    );
}

#[sqlx::test]
async fn listings_do_not_slow_down_with_the_global_number_of_shares(db: PgPool) {
    let w = world(db);
    let a = user(&w, "a").await;
    let root = root_id(&w, a).await;
    let small = dir(&w, a, root, "small").await.node.id;
    file(&w, a, small, "f.txt", "x").await;
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, mime, etag, mtime, created_at) \
         SELECT $1, $2, 'n' || g, TRUE, 'd', 'e', 0, 0 FROM generate_series(1, 100000) g",
    )
    .bind(a)
    .bind(root)
    .execute(&w.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO shares (node_id, sharer_id, token, permissions, created_at) \
         SELECT id, $1, 'tok' || id, 1, 0 FROM nodes WHERE name LIKE 'n%' AND owner_id = $1",
    )
    .bind(a)
    .execute(&w.db)
    .await
    .unwrap();
    sqlx::query("ANALYZE").execute(&w.db).await.unwrap();
    let mut fastest = Duration::MAX;
    for _ in 0..20 {
        let started = Instant::now();
        assert_eq!(w.cloud.files().children(a, small).await.unwrap().len(), 1);
        fastest = fastest.min(started.elapsed());
    }
    assert!(fastest < Duration::from_millis(25), "{fastest:?}");
}
