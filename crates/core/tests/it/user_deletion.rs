use acloud_base::Error;
use acloud_core::shares::{Grantee, NewGrantee};
use acloud_core::teams::EDITOR;
use acloud_core::testing::history;
use acloud_core::users::deletion::{Fate, Outcome};
use acloud_core::users::expiry::expiry_cutoff;
use acloud_files::Permissions;
use sqlx::PgPool;

use crate::common::*;

async fn admin(w: &World) -> i64 {
    let id = user(w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    id
}

fn token_of(grantee: &Grantee) -> String {
    match grantee {
        Grantee::Link { token, .. } => token.clone(),
        _ => String::new(),
    }
}

struct Leaver {
    id: i64,
    docs: i64,
    note: i64,
    token: String,
}

async fn leaver_with_work(w: &World, bob: i64) -> Leaver {
    let id = user(w, "leaver").await;
    let root = root_id(w, id).await;
    let docs = dir(w, id, root, "docs").await.node.id;
    let note = file(w, id, docs, "note.txt", "first").await.node.id;
    file(w, id, docs, "note.txt", "second draft").await;
    let gone = file(w, id, docs, "gone.txt", "bye").await.node.id;
    w.cloud.files().trash(id, gone).await.unwrap();
    share_with(w, id, docs, bob, Permissions::EDITOR).await;
    let link = w
        .cloud
        .shares
        .create(id, docs, NewGrantee::Link, terms(Permissions::READ))
        .await
        .unwrap();
    Leaver {
        id,
        docs,
        note,
        token: token_of(&link.grantee),
    }
}

#[sqlx::test]
async fn the_plan_counts_what_the_account_owns(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let bob = user(&w, "bob").await;
    let leaver = leaver_with_work(&w, bob).await;

    let plan = w.cloud.users.deletion_plan(leaver.id).await.unwrap();

    assert_eq!(plan.files, 2);
    assert_eq!(plan.folders, 1);
    assert_eq!(plan.bytes, "second draft".len() as i64);
    assert_eq!(plan.trashed_bytes, 3);
    assert_eq!(plan.version_bytes, 5);
    assert_eq!(plan.links, 1);
    assert_eq!(plan.shared_with_others, 1);
}

#[sqlx::test]
async fn transferring_to_a_person_keeps_files_versions_shares_and_links_working(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let bob = user(&w, "bob").await;
    let cat = user(&w, "cat").await;
    let leaver = leaver_with_work(&w, bob).await;
    let cat_root = root_id(&w, cat).await;
    let before = etag(&w, cat, cat_root).await;

    let outcome = w
        .cloud
        .users
        .remove(
            &acloud_core::iam::By::System("test"),
            leaver.id,
            Fate::ToUser(cat),
            30,
        )
        .await
        .unwrap();

    assert!(matches!(outcome, Outcome::Transferred { nodes: 3, .. }));
    assert!(matches!(
        w.cloud.users.find(leaver.id).await,
        Err(Error::NotFound)
    ));
    let moved = w.cloud.files().find(cat, leaver.note).await.unwrap();
    assert_eq!(moved.node.owner_id, cat);
    assert_eq!(
        history::versions(&w.cloud, cat, leaver.note)
            .await
            .unwrap()
            .len(),
        1
    );
    let container = w.cloud.files().children(cat, cat_root).await.unwrap();
    assert_eq!(container[0].name, "Files of leaver (leaver)");
    assert_eq!(size(&w, cat, cat_root).await, "second draft".len() as i64);
    assert_ne!(etag(&w, cat, cat_root).await, before);
    let usage = w.cloud.files().usage(cat).await.unwrap();
    assert_eq!(usage.versions, 5);
    assert_eq!(usage.trashed, 3);
    assert!(w.cloud.shares.open_link(&leaver.token).await.is_ok());
    assert!(w.cloud.files().find(bob, leaver.note).await.is_ok());
    let seen = w.cloud.shares.of_node(cat, leaver.docs).await.unwrap();
    assert_eq!(seen.len(), 2);
    assert!(seen.iter().all(|share| share.sharer_id == cat));
    assert_eq!(w.cloud.files().trashed(cat).await.unwrap().len(), 1);
}

#[sqlx::test]
async fn transferring_to_a_team_folder_keeps_links_alive_and_members_in(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let bob = user(&w, "bob").await;
    let ann = user(&w, "ann").await;
    let staff = w.cloud.groups.create("staff").await.unwrap().id;
    w.cloud.groups.set_members(staff, &[ann]).await.unwrap();
    let team = w.cloud.teams.create("Archive", None).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, staff, EDITOR)
        .await
        .unwrap();
    let leaver = leaver_with_work(&w, bob).await;

    w.cloud
        .users
        .remove(
            &acloud_core::iam::By::System("test"),
            leaver.id,
            Fate::ToTeamFolder(team.id),
            30,
        )
        .await
        .unwrap();

    let moved = w.cloud.files().find(ann, leaver.note).await.unwrap();
    assert_eq!(moved.node.owner_id, team.account_id);
    assert!(w.cloud.shares.open_link(&leaver.token).await.is_ok());
    assert_eq!(w.cloud.teams.find(team.id).await.unwrap().used, 12);
}

#[sqlx::test]
async fn a_full_target_refuses_the_transfer_and_changes_nothing(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let bob = user(&w, "bob").await;
    let cat = user(&w, "cat").await;
    sqlx::query("UPDATE users SET quota_bytes = 5 WHERE id = $1")
        .bind(cat)
        .execute(&w.db)
        .await
        .unwrap();
    let leaver = leaver_with_work(&w, bob).await;

    let refused = w
        .cloud
        .users
        .remove(
            &acloud_core::iam::By::System("test"),
            leaver.id,
            Fate::ToUser(cat),
            30,
        )
        .await;

    assert!(matches!(refused, Err(Error::QuotaExceeded)));
    assert!(w.cloud.users.find(leaver.id).await.is_ok());
    assert_eq!(
        w.cloud
            .files()
            .find(leaver.id, leaver.note)
            .await
            .unwrap()
            .node
            .owner_id,
        leaver.id
    );
}

#[sqlx::test]
async fn keeping_the_account_hides_it_and_restores_everything_within_the_period(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let bob = user(&w, "bob").await;
    let leaver = leaver_with_work(&w, bob).await;
    w.cloud.tokens.issue(leaver.id, "laptop").await.unwrap();

    let outcome = w
        .cloud
        .users
        .remove(
            &acloud_core::iam::By::System("test"),
            leaver.id,
            Fate::Keep,
            30,
        )
        .await
        .unwrap();

    assert!(matches!(outcome, Outcome::Kept { .. }));
    assert!(w.cloud.users.credentials(leaver.id).await.is_err());
    assert!(w.cloud.shares.open_link(&leaver.token).await.is_err());
    assert!(
        w.cloud
            .users
            .list("", 50, 0)
            .await
            .unwrap()
            .iter()
            .all(|user| user.id != leaver.id)
    );
    let deleted = w.cloud.users.deleted().await.unwrap();
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].plan.files, 2);
    assert_eq!(
        w.cloud
            .users
            .deletion_plan(leaver.id)
            .await
            .unwrap()
            .app_tokens,
        0
    );
    assert!(matches!(
        w.cloud
            .users
            .delete(&acloud_core::iam::By::System("test"), leaver.id)
            .await,
        Err(Error::Invalid { .. })
    ));
    assert_eq!(w.cloud.users.purge_expired(30).await.unwrap().erased, 0);

    w.cloud
        .users
        .restore(&acloud_core::iam::By::System("test"), leaver.id)
        .await
        .unwrap();

    assert!(w.cloud.users.credentials(leaver.id).await.is_ok());
    assert!(w.cloud.shares.open_link(&leaver.token).await.is_ok());
    assert!(w.cloud.files().find(leaver.id, leaver.note).await.is_ok());
    assert!(w.cloud.users.deleted().await.unwrap().is_empty());
}

#[sqlx::test]
async fn kept_accounts_are_erased_only_after_the_period(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let bob = user(&w, "bob").await;
    let leaver = leaver_with_work(&w, bob).await;
    w.cloud
        .users
        .remove(
            &acloud_core::iam::By::System("test"),
            leaver.id,
            Fate::Keep,
            30,
        )
        .await
        .unwrap();
    sqlx::query("UPDATE users SET deleted_at = deleted_at - 31 * 86400 WHERE id = $1")
        .bind(leaver.id)
        .execute(&w.db)
        .await
        .unwrap();

    assert_eq!(w.cloud.users.purge_expired(30).await.unwrap().erased, 1);

    assert!(matches!(
        w.cloud.users.find(leaver.id).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud
            .users
            .purge(&acloud_core::iam::By::System("test"), leaver.id)
            .await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn nobody_loses_files_by_the_plain_delete_and_the_last_admin_stays(db: PgPool) {
    let w = world(db);
    let root = admin(&w).await;
    let bob = user(&w, "bob").await;
    let leaver = leaver_with_work(&w, bob).await;

    assert!(matches!(
        w.cloud
            .users
            .delete(&acloud_core::iam::By::System("test"), leaver.id)
            .await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        w.cloud
            .users
            .remove(
                &acloud_core::iam::By::System("test"),
                leaver.id,
                Fate::ToUser(leaver.id),
                30
            )
            .await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        w.cloud
            .users
            .remove(
                &acloud_core::iam::By::System("test"),
                leaver.id,
                Fate::ToUser(999),
                30
            )
            .await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud
            .users
            .remove(&acloud_core::iam::By::System("test"), root, Fate::Keep, 30)
            .await,
        Err(Error::Invalid { .. })
    ));
    assert!(w.cloud.users.deleted().await.unwrap().is_empty());
}

const HOUR: i64 = 3600;

async fn deleted_for(w: &World, name: &str, seconds: i64) -> i64 {
    let id = user(w, name).await;
    w.cloud
        .users
        .remove(&acloud_core::iam::By::System("test"), id, Fate::Keep, 30)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET deleted_at = deleted_at - $2 WHERE id = $1")
        .bind(id)
        .bind(seconds)
        .execute(&w.db)
        .await
        .unwrap();
    id
}

async fn purge_entries(w: &World) -> Vec<(Option<i64>, String, String)> {
    sqlx::query_as(
        "SELECT actor_id, object_label, details->>'reason' FROM audit_events \
         WHERE action = 'admin.user.purge' ORDER BY id",
    )
    .fetch_all(&w.db)
    .await
    .unwrap()
}

#[sqlx::test]
async fn an_account_restored_after_it_was_selected_is_not_erased(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let back = deleted_for(&w, "back", 31 * 24 * HOUR).await;
    let cutoff = expiry_cutoff(30);
    assert_eq!(w.cloud.users.expired(cutoff).await.unwrap(), [back]);

    w.cloud
        .users
        .restore(&acloud_core::iam::By::System("test"), back)
        .await
        .unwrap();

    assert!(matches!(
        w.cloud.users.erase_expired(back, cutoff).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud
            .users
            .purge(&acloud_core::iam::By::System("test"), back)
            .await,
        Err(Error::NotFound)
    ));
    assert!(w.cloud.users.find(back).await.is_ok());
    assert!(purge_entries(&w).await.is_empty());
}

#[sqlx::test]
async fn an_account_deleted_again_after_it_was_selected_waits_for_a_new_period(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let back = deleted_for(&w, "back", 31 * 24 * HOUR).await;
    let cutoff = expiry_cutoff(30);
    w.cloud
        .users
        .restore(&acloud_core::iam::By::System("test"), back)
        .await
        .unwrap();
    w.cloud
        .users
        .remove(&acloud_core::iam::By::System("test"), back, Fate::Keep, 30)
        .await
        .unwrap();

    assert!(matches!(
        w.cloud.users.erase_expired(back, cutoff).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn no_retention_value_shortens_the_period_below_one_day(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let young = deleted_for(&w, "young", 23 * HOUR).await;

    for days in [i64::MIN, -1, 0, 1, i64::MAX] {
        let purged = w.cloud.users.purge_expired(days).await.unwrap();
        assert_eq!(purged.erased, 0, "{days}");
    }
    assert!(w.cloud.users.find(young).await.is_ok());

    let old = deleted_for(&w, "old", 25 * HOUR).await;
    assert_eq!(w.cloud.users.purge_expired(0).await.unwrap().erased, 1);
    assert!(w.cloud.users.find(old).await.is_err());
    assert!(w.cloud.users.find(young).await.is_ok());
}

#[sqlx::test]
async fn each_account_erased_at_the_end_of_the_period_is_recorded(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    deleted_for(&w, "first", 32 * 24 * HOUR).await;
    deleted_for(&w, "second", 31 * 24 * HOUR).await;

    assert_eq!(w.cloud.users.purge_expired(30).await.unwrap().erased, 2);

    let reason = "retention period ended".to_owned();
    assert_eq!(
        purge_entries(&w).await,
        [
            (None, "first".to_owned(), reason.clone()),
            (None, "second".to_owned(), reason),
        ]
    );
}
