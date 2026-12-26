use std::collections::HashSet;

use acloud_base::{Ask, Ctx, Error, Place};
use acloud_core::testing::library::every_fourth_a_picture;
use acloud_files::{Of, Permissions, Timeline, View};
use sqlx::PgPool;

use crate::common::*;
use crate::statements::{count, taken};

const MANY: i64 = 20_000;
const NEWEST: i64 = 1_700_000_000;
const ALWAYS: [(i64, i64); 1] = [(i64::MIN, i64::MAX)];

async fn fill(db: &PgPool, folder: i64, many: i64) {
    every_fourth_a_picture(db, folder, many, NEWEST)
        .await
        .unwrap();
}

async fn picture(w: &World, owner: i64, parent: i64, name: &str, mtime: i64) -> i64 {
    let id = file(w, owner, parent, name, name).await.node.id;
    w.cloud.files().set_mtime(owner, id, mtime).await.unwrap();
    id
}

async fn names(w: &World, person: i64, timeline: &Timeline<'_>) -> Vec<String> {
    let files = w.cloud.files();
    let found = files.list(person, Of::Timeline(timeline), Some(100)).await;
    found.unwrap().into_iter().map(|entry| entry.name).collect()
}

#[sqlx::test]
async fn a_timeline_holds_what_a_person_sees_newest_first_and_nothing_else(db: PgPool) {
    let w = world(db.clone());
    let (ann, bob) = (user(&w, "ann").await, user(&w, "bob").await);
    let (home, theirs) = (root_id(&w, ann).await, root_id(&w, bob).await);
    let trip = dir(&w, ann, home, "trip").await.node.id;
    let gone = dir(&w, ann, home, "gone").await.node.id;
    let album = dir(&w, bob, theirs, "album").await.node.id;
    let inner = dir(&w, bob, album, "inner").await.node.id;
    let lost = dir(&w, bob, album, "lost").await.node.id;
    let secret = dir(&w, bob, theirs, "secret").await.node.id;
    let old = dir(&w, bob, theirs, "old").await.node.id;
    picture(&w, ann, home, "own.png", 50).await;
    let starred = picture(&w, ann, trip, "trip.png", 40).await;
    picture(&w, ann, trip, "note.txt", 45).await;
    picture(&w, ann, gone, "gone.png", 46).await;
    picture(&w, bob, album, "album.png", 60).await;
    picture(&w, bob, inner, "inner.png", 30).await;
    picture(&w, bob, lost, "lost.png", 61).await;
    picture(&w, bob, secret, "secret.png", 62).await;
    picture(&w, bob, old, "old.png", 63).await;
    let single = picture(&w, bob, secret, "single.png", 20).await;
    for shared in [album, inner, old, single] {
        share_with(&w, bob, shared, ann, Permissions::READ).await;
    }
    sqlx::query("UPDATE shares SET expires_at = 1 WHERE node_id = $1")
        .bind(old)
        .execute(&db)
        .await
        .unwrap();
    let files = w.cloud.files();
    files.trash(ann, gone).await.unwrap();
    files.trash(bob, lost).await.unwrap();
    files.set_starred(ann, starred, true).await.unwrap();
    let types = ["image/*".to_owned()];
    let all = Timeline {
        types: &types,
        spans: &ALWAYS,
        is_starred: false,
        below: None,
    };
    let below = |folder| Timeline {
        below: Some(folder),
        ..all
    };

    assert_eq!(
        names(&w, ann, &all).await,
        [
            "album.png",
            "own.png",
            "trip.png",
            "inner.png",
            "single.png"
        ]
    );
    let days = [(60, 90), (20, 40)];
    let of_days = Timeline {
        spans: &days,
        ..all
    };
    assert_eq!(
        names(&w, ann, &of_days).await,
        ["album.png", "trip.png", "inner.png", "single.png"]
    );
    let of_stars = Timeline {
        is_starred: true,
        ..all
    };
    assert_eq!(names(&w, ann, &of_stars).await, ["trip.png"]);
    assert_eq!(names(&w, ann, &below(trip)).await, ["trip.png"]);
    assert_eq!(
        names(&w, ann, &below(album)).await,
        ["album.png", "inner.png"]
    );
    let hidden = below(secret);
    let refused = files.list(ann, Of::Timeline(&hidden), Some(100)).await;
    assert!(matches!(refused, Err(Error::NotFound)));
    let found = files.list(ann, Of::Timeline(&all), Some(100)).await;
    let held: Vec<i32> = found
        .unwrap()
        .iter()
        .map(|entry| entry.permissions.bits())
        .collect();
    assert_eq!(held, [1, 31, 31, 1, 1]);
}

#[sqlx::test]
async fn a_timeline_of_many_files_is_bounded_and_costs_as_many_queries_as_a_small_one(db: PgPool) {
    let w = world(db.clone());
    let (ann, bob) = (user(&w, "ann").await, user(&w, "bob").await);
    let (home, theirs) = (root_id(&w, ann).await, root_id(&w, bob).await);
    let own = dir(&w, ann, home, "own").await.node.id;
    let album = dir(&w, bob, theirs, "album").await.node.id;
    share_with(&w, bob, album, ann, Permissions::READ).await;
    let types = ["image/*".to_owned()];
    let all = Timeline {
        types: &types,
        spans: &ALWAYS,
        is_starred: false,
        below: None,
    };
    let files = w.cloud.files();
    let mut asked = Vec::new();
    for many in [8, MANY] {
        sqlx::query("DELETE FROM nodes WHERE NOT is_dir")
            .execute(&db)
            .await
            .unwrap();
        fill(&db, own, many).await;
        fill(&db, album, many).await;
        files.root(ann).await.unwrap();
        count();
        let found = files.list(ann, Of::Timeline(&all), Some(2000)).await;
        let found = found.unwrap();
        asked.push((taken(), found.len()));
        assert!(found.is_sorted_by_key(|entry| -entry.node.mtime));
    }

    assert_eq!(asked, [(2, 4), (2, 1000)]);
}

#[sqlx::test]
async fn a_timeline_that_goes_on_says_so_and_every_page_goes_on_where_the_last_one_ended(
    db: PgPool,
) {
    let w = world(db.clone());
    let ann = user(&w, "ann").await;
    let home = root_id(&w, ann).await;
    fill(&db, home, 8400).await;
    let types = ["image/*".to_owned()];
    let all = Timeline {
        types: &types,
        spans: &ALWAYS,
        is_starred: false,
        below: None,
    };
    let ctx = Ctx::person(ann, &w.cloud.iam);
    let mut c = w.cloud.base.connection().await.unwrap();
    let (mut ask, view) = (Ask::first(u16::MAX), View::default());
    let (mut sizes, mut seen) = (Vec::new(), HashSet::new());
    loop {
        let page = acloud_files::list(&mut c, &ctx, Of::Timeline(&all), &view, &ask).await;
        let page = page.unwrap();
        sizes.push(page.items.len());
        seen.extend(page.items.iter().map(|entry| entry.node.id));
        let Some(next) = page.next else { break };
        ask.from = Place::After(next);
    }

    assert_eq!((sizes, seen.len()), (vec![1000, 1000, 100], 2100));
}
