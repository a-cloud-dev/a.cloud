use acloud_base::{BEING_DELETED, Error, RECEIVES_FILES};
use acloud_core::iam::By;
use acloud_core::testing::leaving::hand_all_but_arrive;
use acloud_core::users::deletion::Fate;
use acloud_people::leaving::{Progress, Step, Steps};
use sqlx::PgPool;

use crate::backup::{KEY, empty_instance};
use crate::common::*;
use crate::handing_over::{all_adds_up, begun};
use crate::leaving::{GONE, OWNED, administrator, count, small_steps, tree_of};

const TEST: By<'static> = By::System("test");

const TAMPERED: [&str; 3] = [
    "ALTER TABLE users DISABLE TRIGGER nobody_leaves_while_receiving",
    "UPDATE users SET is_disabled = TRUE, deleted_at = 1 WHERE username = 'taker'",
    "ALTER TABLE users ENABLE TRIGGER nobody_leaves_while_receiving",
];

async fn the_receiver_vanishes(db: &PgPool) {
    for statement in TAMPERED {
        sqlx::query(statement).execute(db).await.unwrap();
    }
}

fn refused_for<T>(tried: &Result<T, Error>, why: &str) -> bool {
    matches!(tried, Err(Error::Invalid { field: "user", reason }) if reason == why)
}

async fn shown(w: &World) -> Progress {
    let deleted = w.cloud.users.deleted().await.unwrap();
    let mut running = deleted.into_iter().filter_map(|one| one.leaving);
    running.next().unwrap()
}

#[sqlx::test]
async fn who_receives_files_cannot_be_deleted_before_the_end(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let team = w.cloud.teams.create("Archive", None).await.unwrap();
    let one = tree_of(&w, "one").await.person;
    let other = tree_of(&w, "other").await.person;
    begun(&w, one, Fate::ToUser(taker)).await;
    begun(&w, other, Fate::ToTeamFolder(team.id)).await;
    let users = &w.cloud.users;

    let kept = users.remove(&TEST, taker, Fate::Keep, 30).await;
    assert!(refused_for(&kept, RECEIVES_FILES), "{kept:?}");
    let given = users
        .begin_hand_over(&TEST, taker, Fate::ToTeamFolder(team.id))
        .await;
    assert!(refused_for(&given, RECEIVES_FILES), "{given:?}");
    let binned = w.cloud.teams.delete(team.id).await;
    assert!(refused_for(&binned, RECEIVES_FILES), "{binned:?}");

    users.set_disabled(&TEST, taker, true).await.unwrap();
    small_steps(&w).finish(one).await.unwrap();
    small_steps(&w).finish(other).await.unwrap();

    assert!(users.find(one).await.is_err(), "a pause changes nothing");
    assert!(users.find(other).await.is_err());
    all_adds_up(&w).await;
    users.remove(&TEST, taker, Fate::Keep, 30).await.unwrap();
    w.cloud.teams.delete(team.id).await.unwrap();
}

#[sqlx::test]
async fn nothing_brings_an_account_back_while_its_files_go_over(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let third = user(&w, "third").await;
    let leaver = tree_of(&w, "leaver").await.person;
    begun(&w, leaver, Fate::ToUser(taker)).await;
    let users = &w.cloud.users;

    let back = users.restore(&TEST, leaver).await;
    assert!(refused_for(&back, BEING_DELETED));
    let on = users.set_disabled(&TEST, leaver, false).await;
    assert!(refused_for(&on, BEING_DELETED));
    let elsewhere = users
        .begin_hand_over(&TEST, leaver, Fate::ToUser(third))
        .await;
    assert!(refused_for(&elsewhere, BEING_DELETED));
    let gone = users.begin_purge(&TEST, leaver, None).await;
    assert!(refused_for(&gone, BEING_DELETED));
    assert!(users.credentials(leaver).await.is_err());
    begun(&w, leaver, Fate::ToUser(taker)).await;

    let now = shown(&w).await;
    assert_eq!(now.fate(), Fate::ToUser(taker));
    assert_eq!(now.receiver_name.as_deref(), Some("taker"));
    assert!(!now.is_receiver_gone && now.done == 0);
    small_steps(&w).finish(leaver).await.unwrap();
    assert_eq!(count(&w.db, GONE, leaver).await, 1);
}

#[sqlx::test]
async fn without_its_receiver_it_waits_and_another_one_gets_everything(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let third = user(&w, "third").await;
    let own = root_id(&w, taker).await;
    let kept = file(&w, taker, own, "own.txt", "own").await.node.id;
    let tree = tree_of(&w, "leaver").await;
    let all = count(&w.db, OWNED, tree.person).await;
    begun(&w, tree.person, Fate::ToUser(taker)).await;
    small_steps(&w).step(None).await.unwrap();
    the_receiver_vanishes(&w.db).await;

    assert_eq!(small_steps(&w).step(None).await.unwrap(), Step::Failed);
    assert!(shown(&w).await.is_receiver_gone);
    assert!(w.cloud.users.find(tree.person).await.is_ok());

    begun(&w, tree.person, Fate::ToUser(third)).await;
    small_steps(&w).finish(tree.person).await.unwrap();

    assert!(w.cloud.users.find(tree.person).await.is_err());
    assert!(w.cloud.files().find(third, tree.note).await.is_ok());
    assert_eq!(count(&w.db, OWNED, third).await, all + 1);
    let still = "SELECT owner_id FROM nodes WHERE id = $1";
    assert_eq!(count(&w.db, still, kept).await, taker);
    all_adds_up(&w).await;
}

#[sqlx::test]
async fn without_its_receiver_it_can_be_deleted_for_good(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let own = root_id(&w, taker).await;
    let kept = file(&w, taker, own, "own.txt", "own").await.node.id;
    let tree = tree_of(&w, "leaver").await;
    begun(&w, tree.person, Fate::ToUser(taker)).await;
    hand_all_but_arrive(&w.cloud, tree.person).await.unwrap();
    the_receiver_vanishes(&w.db).await;

    let users = &w.cloud.users;
    users.begin_purge(&TEST, tree.person, None).await.unwrap();
    small_steps(&w).finish(tree.person).await.unwrap();

    assert!(users.find(tree.person).await.is_err());
    let there = "SELECT count(*) FROM nodes WHERE id = $1";
    assert_eq!(count(&w.db, there, tree.note).await, 0);
    assert_eq!(count(&w.db, there, kept).await, 1);
    assert_eq!(count(&w.db, OWNED, taker).await, 2);
    all_adds_up(&w).await;
}

#[sqlx::test]
async fn two_servers_hand_over_at_once_while_somebody_presses_again(db: PgPool) {
    let (w, second) = (world(db.clone()), world(db));
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let one = tree_of(&w, "one").await.person;
    let other = tree_of(&w, "other").await.person;
    begun(&w, one, Fate::ToUser(taker)).await;
    begun(&w, other, Fate::ToUser(taker)).await;
    let steps = |w: &World, person: i64| {
        let users = w.cloud.users.clone();
        async move {
            let one_by_one = Steps {
                most: 1,
                ..users.steps()
            };
            one_by_one.finish(person).await
        }
    };
    let pressing = async {
        while second
            .cloud
            .users
            .begin_hand_over(&TEST, one, Fate::ToUser(taker))
            .await
            .is_ok()
        {
            tokio::task::yield_now().await;
        }
    };

    let (a, b, c, d, ()) = tokio::join!(
        steps(&w, one),
        steps(&second, one),
        steps(&w, other),
        steps(&second, other),
        pressing
    );

    for done in [a, b, c, d] {
        done.unwrap();
    }
    let root = root_id(&w, taker).await;
    assert_eq!(
        w.cloud.files().children(taker, root).await.unwrap().len(),
        2
    );
    for person in [one, other] {
        assert_eq!(count(&w.db, GONE, person).await, 1);
    }
    all_adds_up(&w).await;
}

#[sqlx::test]
async fn a_backup_from_the_middle_of_a_hand_over_goes_on(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let tree = tree_of(&w, "leaver").await;
    begun(&w, tree.person, Fate::ToUser(taker)).await;
    assert_eq!(small_steps(&w).step(None).await.unwrap(), Step::Went);
    let dir = tempfile::tempdir().unwrap();
    w.cloud.backups.create(dir.path(), KEY).await.unwrap();

    let (other, _data) = empty_instance().await;
    other.backups.restore(dir.path(), KEY).await.unwrap();

    assert!(other.files().find(taker, tree.note).await.is_err());
    other.users.steps().finish(tree.person).await.unwrap();
    assert!(other.files().find(taker, tree.note).await.is_ok());
    assert!(other.users.find(tree.person).await.is_err());
}

#[sqlx::test]
async fn a_receiver_who_became_full_still_gets_what_was_promised(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let tree = tree_of(&w, "leaver").await;
    begun(&w, tree.person, Fate::ToUser(taker)).await;
    sqlx::query("UPDATE users SET quota_bytes = 1 WHERE id = $1")
        .bind(taker)
        .execute(&w.db)
        .await
        .unwrap();

    small_steps(&w).finish(tree.person).await.unwrap();

    assert!(w.cloud.files().find(taker, tree.note).await.is_ok());
    let root = root_id(&w, taker).await;
    assert!(try_file(&w, taker, root, "more.txt", "more").await.is_err());
}
