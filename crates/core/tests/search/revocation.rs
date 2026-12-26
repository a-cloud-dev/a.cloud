use acloud_core::files::Permissions;
use sqlx::PgPool;

use crate::kit::*;

#[sqlx::test]
async fn an_unshared_folder_disappears_in_the_next_request_without_a_worker(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let bob = user(&w, "bob").await;
    let root = root_id(&w, alice).await;
    let docs = dir(&w, alice, root, "Docs").await.node.id;
    file(&w, alice, docs, "budget.txt", "quarterly budget numbers").await;
    index(&w).await;
    let share = share_with(&w, alice, docs, bob, Permissions::READ).await;
    assert_eq!(titles(&find(&w, bob, "budget").await), ["budget.txt"]);
    w.cloud.shares.delete(alice, share.id).await.unwrap();
    assert!(hits(&find(&w, bob, "budget").await).is_empty());
    assert!(hits(&instant(&w, bob, "budget").await).is_empty());
}

#[sqlx::test]
async fn a_trashed_file_is_hidden_before_the_index_catches_up(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    let note = file(&w, alice, root, "invoice.txt", "invoice 4711").await;
    index(&w).await;
    assert_eq!(titles(&find(&w, alice, "invoice").await).len(), 1);
    w.cloud.files.trash(alice, note.node.id).await.unwrap();
    assert!(hits(&find(&w, alice, "invoice").await).is_empty());
    index(&w).await;
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM search_doc WHERE kind = 1 AND title = 'invoice.txt'",
    )
    .fetch_one(&w.db)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test]
async fn a_removed_group_member_loses_access_at_once(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let bob = user(&w, "bob").await;
    let group = acloud_core::testing::groups::create(&w.cloud, "team")
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&w.cloud, group.id, &[bob])
        .await
        .unwrap();
    let root = root_id(&w, alice).await;
    let docs = dir(&w, alice, root, "Team").await.node.id;
    file(&w, alice, docs, "protokoll.txt", "sitzungsprotokoll").await;
    index(&w).await;
    w.cloud
        .shares
        .create(
            alice,
            docs,
            acloud_core::shares::NewGrantee::Group(group.id),
            terms(Permissions::READ),
        )
        .await
        .unwrap();
    assert_eq!(hits(&find(&w, bob, "protokoll").await).len(), 1);
    acloud_core::testing::groups::set_members(&w.cloud, group.id, &[])
        .await
        .unwrap();
    assert!(hits(&find(&w, bob, "protokoll").await).is_empty());
}

#[sqlx::test]
async fn a_deleted_account_leaves_no_documents_behind(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    file(&w, alice, root, "gone.txt", "gone content").await;
    index(&w).await;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(alice)
        .execute(&w.db)
        .await
        .unwrap();
    index(&w).await;
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM search_doc")
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(left, 0);
}
