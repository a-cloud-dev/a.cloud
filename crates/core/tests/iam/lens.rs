use acloud_base::secret::unix_now;
use acloud_core::files::paging::PageQuery;
use acloud_core::files::{Permissions, Picking, PlaceFilter};
use acloud_core::iam::Principal;
use sqlx::PgPool;

use crate::common::*;

#[sqlx::test]
async fn listings_and_lookups_show_what_the_rules_leave_without_a_check_per_entry(db: PgPool) {
    let w = world(db);
    let _proof = crate::kit::proven(&w.cloud).await;
    let root = user(&w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(root)
        .execute(&w.db)
        .await
        .expect("admin");
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let keepers = acloud_core::testing::groups::create(&w.cloud, "keepers")
        .await
        .expect("group");
    acloud_core::testing::groups::set_members(&w.cloud, keepers.id, &[ben])
        .await
        .expect("members");
    let ann_root = root_id(&w, ann).await;
    let folder = dir(&w, ann, ann_root, "big").await.node.id;
    sqlx::query(
        "INSERT INTO nodes (owner_id, parent_id, name, is_dir, size, mime, blob, etag, mtime, created_at)
         SELECT $1, $2, 'f-' || g || '.txt', FALSE, g, 'text/plain', repeat('a', 64), fresh_etag(), $4, $4
         FROM generate_series(1, $3) AS g",
    )
    .bind(ann)
    .bind(folder)
    .bind(2000_i64)
    .bind(unix_now())
    .execute(&w.db)
    .await
    .expect("seed");
    share_with(&w, ann, folder, ben, Permissions::ALL).await;
    let mut fields = crate::deny(
        "Keepers may not delete or share",
        &["files.node.delete", "files.node.share"],
    );
    fields.principal = Some(Principal::Group(keepers.id));
    crate::rule(&w.cloud, root, &fields).await;
    let iam = &w.cloud.iam;
    let (checks, lookups) = (iam.checks_made(), iam.lookups_made());
    let listed = w.cloud.files.children(ben, folder).await.expect("list");
    assert!(listed.len() >= 2000);
    assert_eq!(iam.checks_made() - checks, 0);
    assert!(iam.lookups_made() - lookups <= 2, "rules and groups, once");
    for entry in &listed {
        assert!(entry.permissions.allows(Permissions::READ));
        assert!(!entry.permissions.allows(Permissions::DELETE));
        assert!(!entry.permissions.allows(Permissions::SHARE));
        assert!(entry.permissions.allows(Permissions::UPDATE));
    }
    let own = w.cloud.files.children(ann, ann_root).await.expect("own");
    assert!(
        own.iter()
            .all(|e| e.permissions.allows(Permissions::DELETE))
    );
    let found = w.cloud.files.find(ben, folder).await.expect("find");
    assert!(!found.permissions.allows(Permissions::DELETE));
}

#[sqlx::test]
async fn a_rule_for_a_group_is_read_without_a_second_connection(db: PgPool) {
    let w = world(db);
    let root = crate::kit::site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let keepers = crate::kit::group(&w, "keepers", &[ann]).await;
    let home = root_id(&w, ann).await;
    dir(&w, ann, home, "plans").await;
    let mut fields = crate::deny("Keepers may not delete", &["files.node.delete"]);
    fields.principal = Some(Principal::Group(keepers));
    crate::rule(&w.cloud, root, &fields).await;
    let narrow = world(one_connection(&w.db).await);
    let files = &narrow.cloud.files;
    let page = PageQuery::default();

    let listed = files.children_window(ann, home, &page).await;
    let found = files.search_in(ann, "plans", 5, PlaceFilter::Any).await;
    let suggested = files.suggest(ann, "plans", 5, &Picking::default()).await;

    assert_eq!(listed.expect("a listing").entries.len(), 1);
    assert_eq!(found.expect("a search").len(), 1);
    assert_eq!(suggested.expect("suggestions").len(), 1);
}

#[sqlx::test]
async fn a_change_reads_the_rules_of_a_group_over_its_own_connection(db: PgPool) {
    let w = world(db);
    let root = crate::kit::site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let keepers = crate::kit::group(&w, "keepers", &[ann]).await;
    let home = root_id(&w, ann).await;
    let mut fields = crate::deny("Keepers may not delete", &["files.node.delete"]);
    fields.principal = Some(Principal::Group(keepers));
    crate::rule(&w.cloud, root, &fields).await;
    let narrow = world(one_connection(&w.db).await);

    let made = narrow.cloud.files.create_dir(ann, home, "plans").await;
    let sent = try_file(&narrow, ann, home, "letter.txt", "hello").await;
    let folder = made.expect("a folder").node.id;
    let refused = narrow.cloud.files.trash(ann, folder).await;

    assert!(sent.is_ok(), "an upload");
    assert!(matches!(refused, Err(acloud_base::Error::Forbidden)));
}
