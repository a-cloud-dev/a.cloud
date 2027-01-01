use acloud_base::secret::unix_now;
use acloud_base::{BEING_DELETED, Error};
use acloud_core::iam::By;
use acloud_core::users::deletion::Fate;
use acloud_files::Permissions;
use acloud_people::leaving::Step;
use sqlx::PgPool;

use crate::common::*;
use crate::handing_over::{all_adds_up, begun};
use crate::leaving::{OWNED, Tree, administrator, count, small_steps, tree_of};

const TEST: By<'static> = By::System("test");
const AN_HOUR: i64 = 3600;

const TAKER_GETS_NOTHING: &str = "CREATE FUNCTION breaks() RETURNS trigger LANGUAGE plpgsql
    AS $$ BEGIN RAISE EXCEPTION 'broken'; END $$;
    CREATE TRIGGER breaks BEFORE UPDATE OF owner_id ON nodes FOR EACH ROW
    WHEN (NEW.owner_id <> OLD.owner_id AND NEW.name LIKE '%.txt') EXECUTE FUNCTION breaks()";
const MENDED: &str = "DROP TRIGGER breaks ON nodes";

async fn sql(w: &World, statement: &'static str) {
    sqlx::raw_sql(statement).execute(&w.db).await.unwrap();
}

async fn fails(w: &World, person: i64, taker: i64, times: usize) {
    for _ in 0..times {
        begun(w, person, Fate::ToUser(taker)).await;
        let step = small_steps(w).step(Some(person)).await.unwrap();
        assert_eq!(step, Step::Failed);
    }
}

async fn for_an_hour(w: &World) {
    sqlx::query("UPDATE accounts_leaving SET failing_since = $1")
        .bind(unix_now() - AN_HOUR)
        .execute(&w.db)
        .await
        .unwrap();
}

async fn has_a_way_out(w: &World) -> bool {
    let deleted = w.cloud.users.deleted().await.unwrap();
    let mut running = deleted.into_iter().filter_map(|one| one.leaving);
    running.next().unwrap().has_a_way_out()
}

struct Stuck {
    w: World,
    taker: i64,
    third: i64,
    tree: Tree,
}

async fn stuck(db: PgPool) -> Stuck {
    let w = world(db);
    administrator(&w).await;
    let taker = user(&w, "taker").await;
    let third = user(&w, "third").await;
    let tree = tree_of(&w, "leaver").await;
    begun(&w, tree.person, Fate::ToUser(taker)).await;
    assert_eq!(small_steps(&w).step(None).await.unwrap(), Step::Went);
    sql(&w, TAKER_GETS_NOTHING).await;
    Stuck {
        w,
        taker,
        third,
        tree,
    }
}

fn refused(tried: &Result<(), Error>) -> bool {
    matches!(tried, Err(Error::Invalid { field: "user", reason }) if reason == BEING_DELETED)
}

#[sqlx::test]
async fn ten_failures_in_a_row_for_an_hour_let_another_one_get_everything(db: PgPool) {
    let Stuck {
        w,
        taker,
        third,
        tree,
    } = stuck(db).await;
    let users = &w.cloud.users;
    fails(&w, tree.person, taker, 9).await;
    for_an_hour(&w).await;
    assert!(!has_a_way_out(&w).await, "nine are not enough");
    let elsewhere = users.begin_hand_over(&TEST, tree.person, Fate::ToUser(third));
    assert!(refused(&elsewhere.await));
    fails(&w, tree.person, taker, 1).await;
    assert!(has_a_way_out(&w).await);
    share_with(
        &w,
        taker,
        root_child(&w, taker).await,
        third,
        Permissions::READ,
    )
    .await;

    sql(&w, MENDED).await;
    begun(&w, tree.person, Fate::ToUser(third)).await;
    assert!(!has_a_way_out(&w).await, "the count begins anew");
    small_steps(&w).finish(tree.person).await.unwrap();

    let files = w.cloud.files();
    assert!(files.find(third, tree.note).await.is_ok());
    assert!(files.find(taker, tree.note).await.is_err());
    assert!(users.find(tree.person).await.is_err());
    all_adds_up(&w).await;
}

async fn root_child(w: &World, person: i64) -> i64 {
    let root = root_id(w, person).await;
    dir(w, person, root, "own").await.node.id
}

#[sqlx::test]
async fn a_step_that_goes_well_or_too_short_a_time_offers_nothing(db: PgPool) {
    let Stuck { w, taker, tree, .. } = stuck(db).await;
    fails(&w, tree.person, taker, 12).await;
    assert!(!has_a_way_out(&w).await, "not for an hour yet");
    let gone = w.cloud.users.begin_purge(&TEST, tree.person, None).await;
    assert!(refused(&gone));
    for_an_hour(&w).await;
    assert!(has_a_way_out(&w).await);

    sql(&w, MENDED).await;
    begun(&w, tree.person, Fate::ToUser(taker)).await;
    let step = small_steps(&w).step(Some(tree.person)).await.unwrap();

    assert_eq!(step, Step::Went);
    assert!(!has_a_way_out(&w).await);
}

#[sqlx::test]
async fn what_keeps_failing_can_be_deleted_for_good(db: PgPool) {
    let Stuck { w, taker, tree, .. } = stuck(db).await;
    let kept = root_child(&w, taker).await;
    fails(&w, tree.person, taker, 10).await;
    for_an_hour(&w).await;
    sql(&w, MENDED).await;

    let users = &w.cloud.users;
    users.begin_purge(&TEST, tree.person, None).await.unwrap();
    small_steps(&w).finish(tree.person).await.unwrap();

    let there = "SELECT count(*) FROM nodes WHERE id = $1";
    assert_eq!(count(&w.db, there, tree.note).await, 0);
    assert_eq!(count(&w.db, there, kept).await, 1);
    assert!(users.find(tree.person).await.is_err());
    all_adds_up(&w).await;
}

async fn stopped_halfway(db: PgPool) -> Stuck {
    let stuck = stuck(db).await;
    let Stuck { w, taker, tree, .. } = &stuck;
    let handed = count(&w.db, OWNED, *taker).await;
    assert!(handed > 1, "some are handed over already");
    assert!(
        count(&w.db, OWNED, tree.person).await > 2,
        "and some are not"
    );
    fails(w, tree.person, *taker, 10).await;
    for_an_hour(w).await;
    stuck
}

#[sqlx::test]
async fn deleting_for_good_names_what_was_handed_over_too(db: PgPool) {
    let Stuck { w, tree, .. } = stopped_halfway(db).await;
    let whole = tree_of(&w, "whole").await.person;
    let plan = w.cloud.users.deletion_plan(whole).await.unwrap();

    let deleted = w.cloud.users.deleted().await.unwrap();

    let shown = deleted.iter().find(|one| one.user.id == tree.person);
    let shown = shown.unwrap();
    assert_eq!(shown.files, plan.files);
    let with_the_new_one = plan.folders + 1;
    assert_eq!(shown.folders, with_the_new_one);
}

#[sqlx::test]
async fn another_receiver_needs_room_for_what_was_handed_over_too(db: PgPool) {
    let Stuck { w, third, tree, .. } = stopped_halfway(db).await;
    let whole = tree_of(&w, "whole").await.person;
    let all = count(&w.db, OWNED, whole).await;
    let most = "UPDATE users SET max_nodes = $2 WHERE id = $1";
    let limited = sqlx::query(most).bind(third).bind(all);
    limited.execute(&w.db).await.unwrap();
    let users = &w.cloud.users;

    let full = users.begin_hand_over(&TEST, tree.person, Fate::ToUser(third));
    assert!(matches!(full.await, Err(Error::QuotaExceeded)));

    let roomier = sqlx::query(most).bind(third).bind(all + 2);
    roomier.execute(&w.db).await.unwrap();
    begun(&w, tree.person, Fate::ToUser(third)).await;
}
