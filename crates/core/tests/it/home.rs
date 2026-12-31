use std::time::{Duration, Instant};

use crate::common::*;
use acloud_base::secret::unix_now;
use acloud_core::home::{Reader, Waiting};
use acloud_files::Permissions;
use sqlx::PgPool;

const FILES: i64 = 10_000;
const BUDGET: Duration = Duration::from_millis(50);

fn reader(id: i64, is_admin: bool) -> Reader {
    Reader { id, is_admin }
}

async fn seed_files(w: &World, user: i64, root: i64) {
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
         SELECT $1, $2, 'file-' || g, FALSE, 100, 'text/plain', repeat('a', 64), fresh_etag(), $4 - g, $4
         FROM generate_series(1, $3) AS g",
    )
    .bind(user)
    .bind(root)
    .bind(FILES)
    .bind(unix_now())
    .execute(&w.db)
    .await
    .unwrap();
}

#[sqlx::test]
#[ignore = "a measurement"]
async fn the_start_page_reads_ten_thousand_files_within_the_budget(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    seed_files(&w, ann, root).await;
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let started = Instant::now();
        let parts = w.cloud.home.read(reader(ann, true)).await;
        best = best.min(started.elapsed());
        assert!(parts.waiting.is_some());
        assert_eq!(parts.recent.as_ref().map(Vec::len), Some(8));
        assert!(parts.notes.is_some());
    }

    assert!(best < BUDGET, "the fastest of five reads took {best:?}");
}

#[sqlx::test]
async fn a_part_that_fails_leaves_the_others_intact(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    sqlx::query("DROP TABLE backup_runs")
        .execute(&w.db)
        .await
        .unwrap();

    let parts = w.cloud.home.read(reader(ann, true)).await;

    assert!(parts.notes.is_none());
    assert!(parts.waiting.is_some() && parts.recent.is_some());
}

#[sqlx::test]
async fn notices_shares_and_storage_wait_in_order(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let root = root_id(&w, bob).await;
    let docs = dir(&w, bob, root, "docs").await.node.id;
    share_with(&w, bob, docs, ann, Permissions::READ).await;
    w.cloud
        .identity
        .notices
        .create(ann, "new_device", "A new device signed in")
        .await
        .unwrap();
    sqlx::query("UPDATE users SET quota_bytes = 100 WHERE id = $1")
        .bind(ann)
        .execute(&w.db)
        .await
        .unwrap();
    let own_root = root_id(&w, ann).await;
    file(&w, ann, own_root, "big.bin", &"x".repeat(95)).await;

    let parts = w.cloud.home.read(reader(ann, false)).await;
    let waiting = parts.waiting.unwrap();

    assert!(matches!(waiting.first(), Some(Waiting::Notice { kind, .. }) if kind == "new_device"));
    assert!(waiting.iter().any(
        |item| matches!(item, Waiting::Shared { name, by, .. } if name == "docs" && by == "bob")
    ));
    assert!(waiting.iter().any(|item| matches!(
        item,
        Waiting::Storage {
            quota_bytes: 100,
            ..
        }
    )));
    assert!(parts.notes.is_none());
}

#[sqlx::test]
async fn administrators_are_told_when_no_backup_is_recent(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;

    let first = w.cloud.home.read(reader(ann, true)).await.notes.unwrap();
    assert_eq!(
        first[0].details.get("days").map(String::as_str),
        Some("never")
    );

    sqlx::query("INSERT INTO backup_runs (finished_at, blob_count, blob_bytes) VALUES ($1, 0, 0)")
        .bind(unix_now() - 9 * 86_400)
        .execute(&w.db)
        .await
        .unwrap();
    let old = w.cloud.home.read(reader(ann, true)).await.notes.unwrap();
    assert_eq!(old[0].details.get("days").map(String::as_str), Some("9"));

    sqlx::query("INSERT INTO backup_runs (finished_at, blob_count, blob_bytes) VALUES ($1, 0, 0)")
        .bind(unix_now())
        .execute(&w.db)
        .await
        .unwrap();
    assert!(
        w.cloud
            .home
            .read(reader(ann, true))
            .await
            .notes
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn the_start_page_choice_is_kept_and_checked(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;

    assert_eq!(w.cloud.home.start_page(ann).await.unwrap(), "home");
    w.cloud.home.set_start_page(ann, "files").await.unwrap();
    assert_eq!(w.cloud.home.start_page(ann).await.unwrap(), "files");
    assert!(w.cloud.home.set_start_page(ann, "mail").await.is_err());
}

#[sqlx::test]
async fn a_stuck_part_is_left_out_and_the_others_still_arrive(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let mut blocker = w.db.begin().await.unwrap();
    sqlx::query("LOCK TABLE backup_runs IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await
        .unwrap();

    let home = w.cloud.home.clone().with_patience(Duration::from_secs(3));
    let parts = home.read(reader(ann, true)).await;

    assert!(parts.notes.is_none());
    assert!(parts.recent.is_some());
}
