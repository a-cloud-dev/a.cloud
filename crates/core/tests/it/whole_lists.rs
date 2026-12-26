use std::collections::HashSet;

use acloud_files::Entry;
use sqlx::PgPool;

use crate::common::*;
use crate::statements::{count, taken};

const MANY: i64 = 4001;

async fn fill(db: &PgPool, person: i64, folder: i64, trashed_at: Option<i64>) {
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, mime, etag, mtime, created_at, trashed_at)
         SELECT $1, $2, 'n' || g || COALESCE('-' || $4::bigint, ''), TRUE, 'd', 'e', 0, 0, $4
         FROM generate_series(1, $3) AS g",
    )
    .bind(person)
    .bind(folder)
    .bind(MANY)
    .bind(trashed_at)
    .execute(db)
    .await
    .unwrap();
}

fn all_of_them(entries: &[Entry]) -> bool {
    let ids: HashSet<i64> = entries.iter().map(|entry| entry.node.id).collect();
    ids.len() == entries.len() && ids.len() == usize::try_from(MANY).unwrap()
}

#[sqlx::test]
async fn a_whole_list_costs_one_query_and_one_for_the_rights_however_long_it_is(db: PgPool) {
    let w = world(db.clone());
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let home = root_id(&w, ann).await;
    let many = dir(&w, ann, home, "many").await.node.id;
    fill(&db, ann, many, None).await;
    fill(&db, ann, home, Some(1)).await;
    for statement in [
        "INSERT INTO stars (user_id, node_id) SELECT owner_id, id FROM nodes WHERE parent_id = $1 AND $2 <> 0",
        "INSERT INTO shares (node_id, sharer_id, user_id, permissions, created_at)
         SELECT id, owner_id, $2, 1, 0 FROM nodes WHERE parent_id = $1",
    ] {
        sqlx::query(statement)
            .bind(many)
            .bind(bob)
            .execute(&db)
            .await
            .unwrap();
    }
    let files = w.cloud.files();

    files.trashed(bob).await.unwrap();
    count();
    let trashed = files.trashed(ann).await.unwrap();
    let of_trash = taken();
    let starred = files.starred(ann).await.unwrap();
    let of_stars = taken();
    let shared = files.shared_with(bob).await.unwrap();
    let of_shares = taken();
    let children = files.children(ann, many).await.unwrap();
    let of_folder = taken();

    assert!(
        [&trashed, &starred, &shared, &children]
            .iter()
            .all(|list| all_of_them(list))
    );
    assert_eq!([of_trash, of_stars, of_shares, of_folder], [2; 4]);
}
