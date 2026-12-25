use acloud_core::files::Permissions;
use acloud_core::iam::{Kind, Principal, Resource};
use acloud_core::secret::unix_now;
use sqlx::PgPool;

use crate::kit::*;

const ENTRIES: i64 = 2_000;

#[sqlx::test]
async fn listing_two_thousand_entries_makes_no_per_entry_check_and_one_write_makes_few(db: PgPool) {
    let w = world(db);
    let _proof = proven(&w.cloud).await;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let root = root_id(&w, ann).await;
    let folder = dir(&w, ann, root, "big").await.node.id;
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
         SELECT $1, $2, 'f-' || g || '.txt', FALSE, g, 'text/plain', repeat('a', 64), fresh_etag(), $4, $4
         FROM generate_series(1, $3) AS g",
    )
    .bind(ann)
    .bind(folder)
    .bind(ENTRIES)
    .bind(unix_now())
    .execute(&w.db)
    .await
    .expect("seed");
    share_with(&w, ann, folder, ben, Permissions::ALL).await;
    let note = file(&w, ann, folder, "note.txt", "x").await.node.id;
    let iam = &w.cloud.iam;
    let (checks, lookups) = (iam.checks_made(), iam.lookups_made());
    let listed = w.cloud.files.children(ben, folder).await.expect("list");
    assert!(listed.len() >= ENTRIES as usize);
    assert_eq!(
        iam.checks_made() - checks,
        0,
        "a listing asks IAM nothing per entry"
    );
    assert!(
        iam.lookups_made() - lookups <= 1,
        "a listing loads the rules at most once, never per entry"
    );
    let (checks, lookups) = (iam.checks_made(), iam.lookups_made());
    w.cloud.files.trash(ben, note).await.expect("trash");
    assert!(iam.checks_made() - checks <= 10, "one write, a few checks");
    assert!(
        iam.lookups_made() - lookups <= 2,
        "and at most one rules load"
    );
}

#[sqlx::test]
async fn one_check_costs_one_held_lookup_however_many_rules_exist(db: PgPool) {
    let w = world(db);
    let _proof = proven(&w.cloud).await;
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let ann_root = root_id(&w, ann).await;
    let note = Resource {
        kind: Kind::Node,
        id: file(&w, ann, ann_root, "n.txt", "x").await.node.id,
    };
    for n in 0..40 {
        let mut fields = crate::deny(&format!("rule {n}"), &["files.node.delete"]);
        fields.principal = Some(Principal::User(ben));
        crate::rule(&w.cloud, root, &fields).await;
    }
    let iam = &w.cloud.iam;
    let read = "files.node.read";
    let _proof = proven(&w.cloud).await;
    iam.require(ann, read, note).await.expect("warm");
    let (checks, lookups) = (iam.checks_made(), iam.lookups_made());
    iam.require(ann, read, note).await.expect("read");
    assert_eq!(iam.checks_made() - checks, 1);
    assert_eq!(iam.lookups_made() - lookups, 1, "the grant, once");
}
