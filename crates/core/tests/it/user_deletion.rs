use acloud_base::Error;
use acloud_core::testing::history;
use acloud_core::users::deletion::{Fate, Outcome};
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, SharedWith};
use acloud_people::gone::{Standing, standing_of};
use sqlx::PgPool;

use crate::common::*;
use acloud_core::iam::By;

const TEST: By<'static> = By::System("test");

async fn admin(w: &World) -> i64 {
    let id = user(w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    id
}

fn token_of(grantee: &SharedWith) -> String {
    match grantee {
        SharedWith::Link { token, .. } => token.clone(),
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
        .shares()
        .create(id, docs, Grantee::Link, terms(Permissions::READ))
        .await
        .unwrap();
    Leaver {
        id,
        docs,
        note,
        token: token_of(&link.with),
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
        .remove(&TEST, leaver.id, Fate::ToUser(cat), 30)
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
    assert!(w.cloud.shares().open_link(&leaver.token).await.is_ok());
    assert!(w.cloud.files().find(bob, leaver.note).await.is_ok());
    let seen = w.cloud.shares().of_node(cat, leaver.docs).await.unwrap();
    assert_eq!(seen.len(), 2);
    assert!(seen.iter().all(|share| share.sharer.id == cat));
    assert_eq!(w.cloud.files().trashed(cat).await.unwrap().len(), 1);
}

#[sqlx::test]
async fn transferring_to_a_team_folder_keeps_links_alive_and_members_in(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let bob = user(&w, "bob").await;
    let ann = user(&w, "ann").await;
    let staff = acloud_core::testing::groups::create(&w.cloud, "staff")
        .await
        .unwrap()
        .id;
    acloud_core::testing::groups::set_members(&w.cloud, staff, &[ann])
        .await
        .unwrap();
    let team = w.cloud.teams.create("Archive", None).await.unwrap();
    w.cloud
        .teams
        .set_group(team.id, staff, Permissions::EDITOR)
        .await
        .unwrap();
    let leaver = leaver_with_work(&w, bob).await;

    w.cloud
        .users
        .remove(&TEST, leaver.id, Fate::ToTeamFolder(team.id), 30)
        .await
        .unwrap();

    let moved = w.cloud.files().find(ann, leaver.note).await.unwrap();
    assert_eq!(moved.node.owner_id, team.account_id);
    assert!(w.cloud.shares().open_link(&leaver.token).await.is_ok());
    assert_eq!(w.cloud.teams.find(team.id).await.unwrap().usage.used, 12);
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
        .remove(&TEST, leaver.id, Fate::ToUser(cat), 30)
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
        .remove(&TEST, leaver.id, Fate::Keep, 30)
        .await
        .unwrap();

    assert!(matches!(outcome, Outcome::Kept { .. }));
    assert!(w.cloud.users.credentials(leaver.id).await.is_err());
    assert!(w.cloud.shares().open_link(&leaver.token).await.is_err());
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
        w.cloud.users.delete(&TEST, leaver.id).await,
        Err(Error::Invalid { .. })
    ));
    assert_eq!(w.cloud.users.purge_expired(30).await.unwrap().erased, 0);

    w.cloud.users.restore(&TEST, leaver.id).await.unwrap();

    assert!(w.cloud.users.credentials(leaver.id).await.is_ok());
    assert!(w.cloud.shares().open_link(&leaver.token).await.is_ok());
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
        .remove(&TEST, leaver.id, Fate::Keep, 30)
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
        w.cloud.users.purge(&TEST, leaver.id).await,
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
        w.cloud.users.delete(&TEST, leaver.id).await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        w.cloud
            .users
            .remove(&TEST, leaver.id, Fate::ToUser(leaver.id), 30)
            .await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        w.cloud
            .users
            .remove(&TEST, leaver.id, Fate::ToUser(999), 30)
            .await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud.users.remove(&TEST, root, Fate::Keep, 30).await,
        Err(Error::Invalid { .. })
    ));
    assert!(w.cloud.users.deleted().await.unwrap().is_empty());
}

#[sqlx::test]
async fn people_erased_before_the_update_are_known_from_the_audit_trail(db: PgPool) {
    let w = world(db);
    admin(&w).await;
    let (gone, away) = (user(&w, "gone").await, user(&w, "away").await);
    for id in [gone, away] {
        w.cloud
            .users
            .remove(&TEST, id, Fate::Keep, 30)
            .await
            .unwrap();
    }
    sqlx::query("UPDATE users SET deleted_at = 1 WHERE id = $1")
        .bind(gone)
        .execute(&w.db)
        .await
        .unwrap();
    assert_eq!(w.cloud.users.purge_expired(30).await.unwrap().erased, 1);
    sqlx::query("DELETE FROM people_gone")
        .execute(&w.db)
        .await
        .unwrap();
    let migration = include_str!("../../migrations/1470_people_gone.sql");
    let from_the_trail = &migration[migration.rfind("INSERT INTO").unwrap()..];

    sqlx::query(from_the_trail).execute(&w.db).await.unwrap();

    let mut connection = w.db.acquire().await.unwrap();
    let asked = [Some(gone), Some(away), Some(987_654)];
    let found = standing_of(&mut connection, &asked).await.unwrap();
    assert_eq!(found, [Standing::Gone, Standing::Away, Standing::Unknown]);
}
