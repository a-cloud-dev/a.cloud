use acloud_base::Error;
use acloud_core::iam::Principal;
use acloud_files::Permissions;

use sqlx::PgPool;

use crate::common::*;

#[sqlx::test]
async fn a_rule_can_remove_one_file_permission_from_a_group_even_for_the_owner(db: PgPool) {
    let w = world(db);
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
    acloud_core::testing::groups::set_members(&w.cloud, keepers.id, &[ann, ben])
        .await
        .expect("members");
    let ann_root = root_id(&w, ann).await;
    let folder = dir(&w, ann, ann_root, "shared").await.node.id;
    let note = file(&w, ann, folder, "n.txt", "x").await.node.id;
    share_with(&w, ann, folder, ben, Permissions::ALL).await;
    let fields = crate::deny("Keepers may not delete", &["files.node.delete"]);
    let fields = acloud_core::iam::RuleFields {
        principal: Some(Principal::Group(keepers.id)),
        ..fields
    };
    let made = crate::rule(&w.cloud, root, &fields).await;
    assert!(matches!(
        w.cloud.files().trash(ann, note).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        w.cloud.files().trash(ben, note).await,
        Err(Error::Forbidden)
    ));
    w.cloud
        .iam
        .delete_rule(&w.cloud.by(root), made.id)
        .await
        .expect("delete rule");
    w.cloud
        .files()
        .trash(ben, note)
        .await
        .expect("allowed again");
}

#[sqlx::test]
async fn who_may_not_delete_empties_no_bin_but_may_bring_back(db: PgPool) {
    let w = world(db);
    let root = user(&w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(root)
        .execute(&w.db)
        .await
        .expect("admin");
    let ann = user(&w, "ann").await;
    let top = root_id(&w, ann).await;
    let note = file(&w, ann, top, "n.txt", "x").await.node.id;
    w.cloud.files().trash(ann, note).await.expect("trash");
    let fields = acloud_core::iam::RuleFields {
        principal: Some(Principal::User(ann)),
        ..crate::deny("Ann may not delete", &["files.node.delete"])
    };
    crate::rule(&w.cloud, root, &fields).await;

    let purged = w.cloud.files().purge(ann, note).await;
    let emptied = w.cloud.files().empty_trash(ann).await;

    assert!(matches!(purged, Err(Error::Forbidden)));
    assert!(matches!(emptied, Err(Error::Forbidden)));
    w.cloud.files().restore(ann, note).await.expect("restore");
}

#[sqlx::test]
async fn who_may_no_longer_change_a_file_cannot_keep_its_lock(db: PgPool) {
    let w = world(db);
    let root = user(&w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(root)
        .execute(&w.db)
        .await
        .expect("admin");
    let ann = user(&w, "ann").await;
    let top = root_id(&w, ann).await;
    let note = file(&w, ann, top, "n.txt", "x").await.node.id;
    let wanted = acloud_files::locks::NewLock {
        node_id: note,
        is_exclusive: true,
        is_infinite: false,
        owner_info: "editor",
        timeout: 60,
    };
    let locked = acloud_core::testing::locks::lock(&w.cloud, ann, &wanted).await;
    let token = locked.expect("locked").token;
    let fields = acloud_core::iam::RuleFields {
        principal: Some(Principal::User(ann)),
        ..crate::deny("Ann may not change", &["files.node.update"])
    };
    crate::rule(&w.cloud, root, &fields).await;

    let kept = acloud_core::testing::locks::refresh(&w.cloud, ann, note, &token).await;

    assert!(matches!(kept, Err(Error::Forbidden)), "{kept:?}");
}

#[sqlx::test]
async fn who_may_not_change_a_file_cannot_lock_it(db: PgPool) {
    let w = world(db);
    let root = user(&w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(root)
        .execute(&w.db)
        .await
        .expect("admin");
    let ann = user(&w, "ann").await;
    let top = root_id(&w, ann).await;
    let note = file(&w, ann, top, "n.txt", "x").await.node.id;
    let fields = acloud_core::iam::RuleFields {
        principal: Some(Principal::User(ann)),
        ..crate::deny("Ann may not change", &["files.node.update"])
    };
    crate::rule(&w.cloud, root, &fields).await;
    let wanted = acloud_files::locks::NewLock {
        node_id: note,
        is_exclusive: true,
        is_infinite: false,
        owner_info: "editor",
        timeout: 60,
    };

    let locked = acloud_core::testing::locks::lock(&w.cloud, ann, &wanted).await;

    assert!(matches!(locked, Err(Error::Forbidden)), "{locked:?}");
}
