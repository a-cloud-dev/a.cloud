use acloud_base::Error;
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, SharedWith, Terms};
use sqlx::PgPool;

use crate::common::*;
use crate::statements::{count, taken};

const LEVELS: usize = 40;
const NEIGHBOURS: i32 = 500;
const MOST_STATEMENTS: usize = 8;
const NOBODY: i64 = 9_000_000_000;

async fn link_to(w: &World, person: i64, node: i64) -> String {
    let shares = w.cloud.shares();
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: None,
    };
    let made = shares.create(person, node, Grantee::Link, terms).await;
    let SharedWith::Link { token, .. } = made.unwrap().with else {
        unreachable!("a link was asked for")
    };
    token
}

async fn fill(w: &World, folder: i64) {
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, mime, etag, mtime, created_at)
         SELECT owner_id, id, 'n' || g, TRUE, mime, fresh_etag(), 0, 0
         FROM nodes, generate_series(1, $2) g WHERE id = $1",
    )
    .bind(folder)
    .bind(NEIGHBOURS)
    .execute(&w.db)
    .await
    .unwrap();
}

#[sqlx::test]
async fn a_guest_finds_a_file_of_a_link_without_a_walk_through_the_tree(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let top = dir(&w, ann, root, "top").await.node.id;
    let mut trail = vec![top];
    let mut folder = top;
    for level in 0..LEVELS {
        fill(&w, folder).await;
        folder = dir(&w, ann, folder, &format!("d{level}")).await.node.id;
        trail.push(folder);
    }
    let deep = file(&w, ann, folder, "deep.txt", "x").await.node.id;
    trail.push(deep);
    let token = link_to(&w, ann, top).await;
    let shares = w.cloud.shares();

    count();
    let found = shares.link_find(&token, deep).await.unwrap();
    let for_deep = taken();
    let missing = shares.link_find(&token, NOBODY).await;
    let for_missing = taken();

    assert_eq!(found.entry.name, "deep.txt");
    let crumbs: Vec<i64> = found.crumbs.iter().map(|crumb| crumb.id).collect();
    assert_eq!(crumbs, trail);
    assert_eq!(found.crumbs[0].name, "top");
    assert!(matches!(missing, Err(Error::NotFound)));
    for statements in [for_deep, for_missing] {
        assert!((1..=MOST_STATEMENTS).contains(&statements), "{statements}");
    }
}

#[sqlx::test]
async fn a_link_finds_only_what_it_shows(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let top = dir(&w, ann, root, "top").await.node.id;
    let inner = dir(&w, ann, top, "inner").await.node.id;
    let inside = file(&w, ann, inner, "in.txt", "x").await.node.id;
    let outside = file(&w, ann, root, "out.txt", "x").await.node.id;
    let token = link_to(&w, ann, top).await;
    let shares = w.cloud.shares();

    let itself = shares.link_find(&token, top).await.unwrap();
    assert_eq!(itself.entry, shares.link_entry(&token, &[]).await.unwrap());
    assert_eq!(itself.crumbs.len(), 1);
    let listed = shares.link_children(&token, inner).await.unwrap();
    let found = shares.link_find(&token, inside).await.unwrap();
    assert_eq!(found.entry, listed[0]);
    for hidden in [root, outside] {
        let refused = shares.link_find(&token, hidden).await;
        assert!(matches!(refused, Err(Error::NotFound)));
    }
    let unknown = shares.link_find("no such token", inside).await;
    assert!(matches!(unknown, Err(Error::NotFound)));

    w.cloud.files().trash(ann, inner).await.unwrap();
    for trashed in [inner, inside] {
        let refused = shares.link_find(&token, trashed).await;
        assert!(matches!(refused, Err(Error::NotFound)));
    }
}
