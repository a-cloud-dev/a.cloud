use crate::common::*;
use acloud_files::{Crumb, Permissions, Within};
use sqlx::PgPool;

fn above(trail: &[Crumb]) -> Option<(i64, &str, bool)> {
    let folder = trail.iter().rev().nth(1)?;
    Some((folder.id, folder.name.as_str(), folder.is_team))
}

#[sqlx::test]
async fn a_file_is_placed_in_its_folder_as_the_person_sees_it(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let ann_root = root_id(&w, ann).await;
    let bob_root = root_id(&w, bob).await;
    let at_root = file(&w, ann, ann_root, "top.txt", "x").await.node.id;
    let reports = dir(&w, ann, ann_root, "Reports").await.node.id;
    let in_folder = file(&w, ann, reports, "q1.txt", "x").await.node.id;
    let shared = dir(&w, bob, bob_root, "Plans").await.node.id;
    let inside = file(&w, bob, shared, "plan.txt", "x").await.node.id;
    share_with(&w, bob, shared, ann, Permissions::READ).await;

    let found = w
        .cloud
        .files()
        .paths(ann, &[at_root, in_folder, shared, inside])
        .await
        .unwrap();

    assert_eq!(above(&found[&at_root]), Some((ann_root, "", false)));
    assert_eq!(above(&found[&in_folder]), Some((reports, "Reports", false)));
    assert_eq!(above(&found[&shared]), Some((ann_root, "", false)));
    assert_eq!(above(&found[&inside]), Some((shared, "Plans", false)));
}

#[sqlx::test]
async fn a_folder_the_person_cannot_see_is_never_named(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let bob_root = root_id(&w, bob).await;
    let secret = dir(&w, bob, bob_root, "Secret plans").await.node.id;
    let leaf = file(&w, bob, secret, "leaf.txt", "x").await.node.id;
    share_with(&w, bob, leaf, ann, Permissions::READ).await;

    let found = w.cloud.files().paths(ann, &[leaf]).await.unwrap();

    let home = root_id(&w, ann).await;
    assert_eq!(above(&found[&leaf]), Some((home, "", false)));
}

#[sqlx::test]
async fn files_in_a_team_folder_are_placed_under_its_name(db: PgPool) {
    let w = world(db);
    let team = w.cloud.teams.create("Archive", None).await.unwrap();
    let kept = file(&w, team.account_id, team.node_id, "kept.txt", "x")
        .await
        .node
        .id;

    let found = w
        .cloud
        .files()
        .paths(team.account_id, &[kept])
        .await
        .unwrap();

    assert_eq!(above(&found[&kept]), Some((team.node_id, "Archive", true)));
}

#[sqlx::test]
async fn the_place_filter_applies_before_the_limit_of_the_search(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let wanted = dir(&w, ann, root, "Wanted").await.node.id;
    let lost = file(&w, ann, wanted, "invoice-needle.txt", "x")
        .await
        .node
        .id;
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
         SELECT $1, $2, 'invoice-needle-' || g, FALSE, 1, 'text/plain', repeat('a', 64), fresh_etag(), 4000000000 + g, 4000000000
         FROM generate_series(1, 2500) AS g",
    )
    .bind(ann)
    .bind(root)
    .execute(&w.db)
    .await
    .unwrap();

    let everywhere = w.cloud.files().search(ann, "needle", 100).await.unwrap();
    let in_place = w
        .cloud
        .files()
        .search_in(ann, "needle", 100, Within::Folder(wanted))
        .await
        .unwrap();

    assert!(everywhere.iter().all(|entry| entry.node.id != lost));
    assert_eq!(
        in_place
            .iter()
            .map(|entry| entry.node.id)
            .collect::<Vec<_>>(),
        [lost]
    );
    let at_root = w
        .cloud
        .files()
        .search_in(ann, "needle", 5, Within::Own)
        .await
        .unwrap();
    assert_eq!(at_root.len(), 5);
}

#[sqlx::test]
async fn searching_a_shared_place_finds_only_what_others_shared_and_never_unseen_folders(
    db: PgPool,
) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let ann_root = root_id(&w, ann).await;
    let bob_root = root_id(&w, bob).await;
    file(&w, ann, ann_root, "mine-needle.txt", "x").await;
    let theirs = dir(&w, bob, bob_root, "needle folder").await.node.id;
    share_with(&w, bob, theirs, ann, Permissions::READ).await;
    let hidden = dir(&w, bob, bob_root, "Hidden").await.node.id;
    file(&w, bob, hidden, "needle-secret.txt", "x").await;

    let shared = w
        .cloud
        .files()
        .search_in(ann, "needle", 50, Within::Shared)
        .await
        .unwrap();
    let inside_hidden = w
        .cloud
        .files()
        .search_in(ann, "needle", 50, Within::Folder(hidden))
        .await
        .unwrap();

    assert_eq!(
        shared
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        ["needle folder"]
    );
    assert!(inside_hidden.is_empty());
}
