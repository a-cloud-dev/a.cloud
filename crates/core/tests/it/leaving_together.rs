use acloud_base::Error;
use acloud_base::notices::{Notice, notify};
use acloud_core::iam::By;
use acloud_core::users::deletion::Fate;
use acloud_files::Permissions;
use acloud_files::shares::Grantee;
use acloud_people::leaving::{Step, Steps};
use sqlx::PgPool;

use crate::common::*;
use crate::leaving::{administrator, closed, count, small_steps, tree_of};

const TEST: By<'static> = By::System("test");
const MANY: usize = 30;

const TRACES: &str = "SELECT (SELECT count(*) FROM suite_notifications WHERE user_id = $1)
    + (SELECT count(*) FROM notices WHERE user_id = $1)
    + (SELECT count(*) FROM shares WHERE sharer_id = $1 OR user_id = $1)
    + (SELECT count(*) FROM stars WHERE user_id = $1)
    + (SELECT count(*) FROM node_properties WHERE user_id = $1)";

const BREAKS_ABOVE_ONE: &str = "CREATE FUNCTION breaks() RETURNS trigger LANGUAGE plpgsql
    AS $$ BEGIN IF (SELECT count(*) FROM gone) > 1 THEN RAISE EXCEPTION 'too much at once';
    END IF; RETURN NULL; END $$;
    CREATE TRIGGER breaks AFTER DELETE ON nodes REFERENCING OLD TABLE AS gone
    FOR EACH STATEMENT EXECUTE FUNCTION breaks()";

#[sqlx::test]
async fn beginning_again_while_steps_run_stops_neither(db: PgPool) {
    let (w, second) = (world(db.clone()), world(db));
    administrator(&w).await;
    let leaver = tree_of(&w, "leaver").await.person;
    closed(&w, leaver).await;
    let one_by_one = Steps {
        most: 1,
        ..w.cloud.users.steps()
    };

    let stepping = async {
        let mut failed = 0;
        loop {
            match one_by_one.step(Some(leaver)).await.unwrap() {
                Step::Gone => break failed,
                Step::Failed => failed += 1,
                Step::Went | Step::Waits => tokio::task::yield_now().await,
            }
        }
    };
    let pressing = async {
        loop {
            match second.cloud.users.begin_purge(&TEST, leaver, None).await {
                Ok(()) => tokio::task::yield_now().await,
                end => break end,
            }
        }
    };
    let (failed, end) = tokio::join!(stepping, pressing);

    assert_eq!(failed, 0);
    assert!(matches!(end, Err(Error::NotFound)), "{end:?}");
}

#[sqlx::test]
async fn a_step_that_is_too_large_shrinks_to_a_single_entry(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let leaver = tree_of(&w, "leaver").await.person;
    closed(&w, leaver).await;
    sqlx::raw_sql(BREAKS_ABOVE_ONE)
        .execute(&w.db)
        .await
        .unwrap();

    for _ in 0..100 {
        let users = &w.cloud.users;
        match users.begin_purge(&TEST, leaver, None).await {
            Ok(()) => users.steps().step(Some(leaver)).await.unwrap(),
            Err(_) => break,
        };
    }

    assert!(w.cloud.users.find(leaver).await.is_err());
}

#[sqlx::test]
async fn the_last_step_finds_nothing_large(db: PgPool) {
    let w = world(db);
    administrator(&w).await;
    let mate = user(&w, "mate").await;
    let leaver = user(&w, "leaver").await;
    let root = root_id(&w, mate).await;
    for number in 0..MANY {
        let ours = dir(&w, mate, root, &format!("ours-{number}")).await.node.id;
        share_with(&w, mate, ours, leaver, Permissions::ALL).await;
        let shares = w.cloud.shares();
        let read = terms(Permissions::READ);
        shares
            .create(leaver, ours, Grantee::Link, read)
            .await
            .unwrap();
        w.cloud
            .files()
            .set_starred(leaver, ours, true)
            .await
            .unwrap();
        let notices = &w.cloud.identity.notices;
        notices.create(leaver, "test", "told").await.unwrap();
        tell(&w, leaver).await;
    }
    w.cloud
        .users
        .remove(&TEST, leaver, Fate::Keep, 30)
        .await
        .unwrap();
    w.cloud
        .users
        .begin_purge(&TEST, leaver, None)
        .await
        .unwrap();

    let mut left = count(&w.db, TRACES, leaver).await;
    assert!(left >= 5 * MANY as i64, "{left}");
    while small_steps(&w).step(Some(leaver)).await.unwrap() == Step::Went {
        let now = count(&w.db, TRACES, leaver).await;
        assert!(left - now <= 8, "{left} to {now} in one step");
        left = now;
    }

    assert_eq!(left, 0);
    assert!(w.cloud.users.find(leaver).await.is_err());
}

async fn tell(w: &World, person: i64) {
    let notice = Notice {
        app: "files",
        kind: "test",
        title: "Told",
        details: std::collections::BTreeMap::new(),
        href: None,
    };
    let mut tx = w.cloud.base.begin();
    notify(&mut tx, &[person], &notice).await.unwrap();
    tx.commit().await.unwrap();
}
