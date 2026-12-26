use std::time::{Duration, Instant};

use crate::common::*;
use acloud_base::secret::unix_now;
use acloud_core::files::Permissions;
use acloud_core::files::paging::PageQuery;
use sqlx::PgPool;

const ENTRIES: i64 = 8_000;
const WATCHDOG: Duration = Duration::from_secs(5);

async fn seed(w: &World, user: i64, parent: i64, count: i64) {
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
         SELECT $1, $2, 'file-' || g || CASE WHEN g % 4 = 0 THEN '.png' ELSE '.txt' END, FALSE, g, CASE WHEN g % 4 = 0 THEN 'image/png' ELSE 'text/plain' END, repeat('a', 64), fresh_etag(), $4 - g, $4
         FROM generate_series(1, $3) AS g",
    )
    .bind(user)
    .bind(parent)
    .bind(count)
    .bind(unix_now())
    .execute(&w.db)
    .await
    .unwrap();
}

fn query(limit: usize) -> PageQuery {
    PageQuery {
        limit: Some(limit),
        ..PageQuery::default()
    }
}

#[sqlx::test]
async fn the_first_page_of_a_folder_with_eight_thousand_entries_beats_loading_everything(
    db: PgPool,
) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    seed(&w, ann, root, ENTRIES).await;

    let (mut pages, mut all_loads) = (Vec::new(), Vec::new());
    for _ in 0..15 {
        let started = Instant::now();
        let window = w
            .cloud
            .files
            .children_window(ann, root, &query(200))
            .await
            .unwrap();
        pages.push(started.elapsed());
        assert_eq!((window.entries.len(), window.total), (200, ENTRIES));
        let started = Instant::now();
        let all = w.cloud.files.children(ann, root).await.unwrap();
        all_loads.push(started.elapsed());
        assert_eq!(all.len(), 8_000);
    }
    pages.sort_unstable();
    all_loads.sort_unstable();
    let (page, everything) = (pages[pages.len() / 2], all_loads[all_loads.len() / 2]);

    assert!(
        page * 5 < everything * 4,
        "the first page took {page:?}, loading everything {everything:?}"
    );
    assert!(page < WATCHDOG, "the first page took {page:?}");
}

#[sqlx::test]
async fn walking_the_cursor_visits_every_entry_once_even_while_files_arrive(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    dir(&w, ann, root, "a folder").await;
    seed(&w, ann, root, 1_200).await;

    let mut seen = Vec::new();
    let mut after = None;
    let mut inserted = false;
    loop {
        let page = PageQuery {
            limit: Some(500),
            after: after.clone(),
            ..PageQuery::default()
        };
        let window = w
            .cloud
            .files
            .children_window(ann, root, &page)
            .await
            .unwrap();
        seen.extend(window.entries.iter().map(|entry| entry.node.id));
        if !inserted {
            file(&w, ann, root, "aaa-arrived-late.txt", "x").await;
            inserted = true;
        }
        after = window.next;
        if after.is_none() {
            break;
        }
    }

    let mut unique = seen.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!((seen.len(), unique.len()), (1_201, 1_201));
}

#[sqlx::test]
async fn sorting_filters_totals_and_the_selection_follow_the_query(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    dir(&w, ann, root, "zeta").await;
    dir(&w, ann, root, "alpha").await;
    seed(&w, ann, root, 40).await;

    let by_size = PageQuery {
        sort: Some("size".into()),
        dir: Some("desc".into()),
        limit: Some(5),
        ..PageQuery::default()
    };
    let window = w
        .cloud
        .files
        .children_window(ann, root, &by_size)
        .await
        .unwrap();
    let names: Vec<&str> = window
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(&names[..2], ["alpha", "zeta"]);
    assert_eq!(window.folders, 2);
    assert!(window.entries[2].node.size > window.entries[3].node.size);

    let images = PageQuery {
        kind: Some("image".into()),
        ..PageQuery::default()
    };
    let window = w
        .cloud
        .files
        .children_window(ann, root, &images)
        .await
        .unwrap();
    assert_eq!((window.total, window.entries.len()), (10, 10));
    let only_folders = PageQuery {
        kind: Some("folder".into()),
        ..PageQuery::default()
    };
    assert_eq!(
        w.cloud
            .files
            .select_children(ann, root, &only_folders)
            .await
            .unwrap()
            .len(),
        2
    );

    let natural = w
        .cloud
        .files
        .children_window(ann, root, &query(12))
        .await
        .unwrap();
    let files: Vec<&str> = natural
        .entries
        .iter()
        .skip(2)
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(&files[..3], ["file-1.txt", "file-2.txt", "file-3.txt"]);
    let weight = PageQuery {
        sort: Some("weight".into()),
        ..PageQuery::default()
    };
    assert!(
        w.cloud
            .files
            .children_window(ann, root, &weight)
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn shared_folders_appear_in_the_root_page_and_nothing_else_leaks(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let bob_root = root_id(&w, bob).await;
    let shared = dir(&w, bob, bob_root, "shared with ann").await.node.id;
    dir(&w, bob, bob_root, "private").await;
    share_with(&w, bob, shared, ann, Permissions::VIEWER).await;
    let ann_root = root_id(&w, ann).await;

    let window = w
        .cloud
        .files
        .children_window(ann, ann_root, &query(50))
        .await
        .unwrap();
    let names: Vec<&str> = window
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, ["shared with ann"]);
    assert!(window.entries[0].is_mount);
    assert!(
        w.cloud
            .files
            .children_window(ann, bob_root, &query(50))
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn a_page_can_start_at_a_chosen_entry_when_it_is_not_on_the_first_page(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    seed(&w, ann, root, 30).await;
    let all = w
        .cloud
        .files
        .children_window(ann, root, &query(30))
        .await
        .unwrap();
    let names: Vec<&str> = all
        .entries
        .iter()
        .map(|entry| entry.node.name.as_str())
        .collect();
    let far = all.entries[22].node.id;
    let near = all.entries[3].node.id;

    let from_far = PageQuery {
        start_at: Some(far),
        ..query(10)
    };
    let window = w
        .cloud
        .files
        .children_window(ann, root, &from_far)
        .await
        .unwrap();
    assert_eq!(window.entries[0].node.id, far);
    assert_eq!(window.entries[0].node.name, names[22]);
    assert_eq!(window.total, 30);

    let from_near = PageQuery {
        start_at: Some(near),
        ..query(10)
    };
    let window = w
        .cloud
        .files
        .children_window(ann, root, &from_near)
        .await
        .unwrap();
    assert_eq!(window.entries[0].node.name, names[0]);

    let missing = PageQuery {
        start_at: Some(i64::MAX),
        ..query(10)
    };
    let window = w
        .cloud
        .files
        .children_window(ann, root, &missing)
        .await
        .unwrap();
    assert_eq!(window.entries[0].node.name, names[0]);
}
