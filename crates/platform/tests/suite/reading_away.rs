use acloud_core::iam::By;
use acloud_files::Permissions;
use acloud_platform::{Asking, ReadingState};
use acloud_rights::Error as CapabilityError;
use sqlx::{PgPool, Postgres, Transaction};

use crate::drive::{background, give, own_file, share};
use crate::harness::{Env, SCOPE};
use crate::reading_feed::{allow, changed, since};
use crate::watch::{heard, heard_at, now};
use crate::work::disable;

const PDFS: Asking<'static> = Asking {
    kind: "application/pdf",
    after: None,
    limit: 10,
    is_newest_first: false,
};

async fn let_in_again(env: &Env, person: i64) {
    let by = By::System("test");
    env.cloud
        .users
        .set_disabled(&by, person, false)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disabled_person_reads_nothing_and_their_yes_counts_again_afterwards() {
    let env = Env::new().await;
    let file = own_file(&env, env.bob, "agreed.pdf").await;
    allow(&env, env.bob, false).await;
    let drive = &env.capabilities.drive;
    let job = background(&env);
    let bob = env.bob.to_string();
    let before = drive.reading(&job, Some(&bob)).await.unwrap();
    assert_eq!(before.state, ReadingState::Given);

    disable(&env, env.bob).await;
    let away = drive.reading(&job, Some(&bob)).await.unwrap();
    let listed = drive.mine(&job, Some(&bob), PDFS).await;
    let followed = drive.changes(&job, Some(&bob), (None, 10)).await;

    assert_eq!(away.state, ReadingState::NotAsked);
    assert_eq!((away.kinds.len(), away.since), (0, None));
    assert!(matches!(listed, Err(CapabilityError::Denied)));
    assert!(matches!(followed, Err(CapabilityError::Denied)));

    let_in_again(&env, env.bob).await;
    assert_eq!(drive.reading(&job, Some(&bob)).await.unwrap(), before);
    assert_eq!(changed(&since(&env, env.bob, None).await), [file]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_somebody_else_gave_the_app_is_not_read_for_a_disabled_person() {
    let env = Env::new().await;
    let file = own_file(&env, env.ada, "lent.txt").await;
    share(&env, file, Permissions::READ).await;
    give(&env, env.ada, file, false).await.unwrap();
    let drive = &env.capabilities.drive;
    let job = background(&env);
    let bob = env.bob.to_string();
    let asked = [file.to_string()];
    assert_eq!(drive.still(&job, Some(&bob), &asked).await.unwrap(), asked);

    disable(&env, env.bob).await;
    let away = drive.still(&job, Some(&bob), &asked).await.unwrap();

    assert_eq!(away, Vec::<String>::new());
    let_in_again(&env, env.bob).await;
    assert_eq!(drive.still(&job, Some(&bob), &asked).await.unwrap(), asked);
}

const MINUTE: i64 = 60_000_000;
const DAY: i64 = 24 * 60 * MINUTE;
const HOLD: &str = "SELECT 1 FROM plugin_kind_grants WHERE person_id = $1 FOR UPDATE";
const DISABLE: &str = "UPDATE users SET is_disabled = true WHERE id = $1";
const IS_HELD_UP: &str = "SELECT EXISTS (SELECT 1 FROM pg_stat_activity
    WHERE datname = current_database() AND wait_event_type = 'Lock')";

async fn disabled_while_held(env: &Env, person: i64, feed: i64) -> Transaction<'static, Postgres> {
    let mut tx = env.cloud.db.begin().await.unwrap();
    for (statement, whose) in [(HOLD, feed), (DISABLE, person)] {
        sqlx::query(statement)
            .bind(whose)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    tx
}

async fn until_held_up(db: &PgPool) {
    while !sqlx::query_scalar::<_, bool>(IS_HELD_UP)
        .fetch_one(db)
        .await
        .unwrap()
    {
        tokio::task::yield_now().await;
    }
}

async fn bob_goes_while_the_feed_waits(env: &Env, of: i64, at: i64) {
    let holding = disabled_while_held(env, env.bob, of).await;
    let going = async {
        until_held_up(&env.cloud.db).await;
        holding.commit().await.unwrap();
    };
    tokio::join!(env.capabilities.gifts.watch_reading(SCOPE, at), going);
}

async fn bob_hears_only_of(env: &Env, files: &[i64], cursor: &str) {
    let_in_again(env, env.bob).await;
    let after = since(env, env.bob, Some(cursor)).await;
    assert_eq!((changed(&after), after.gone), (files.to_vec(), vec![]));
}

#[tokio::test(flavor = "multi_thread")]
async fn somebody_disabled_before_their_turn_loses_no_file() {
    let env = Env::new().await;
    for person in [env.ada, env.bob] {
        own_file(&env, person, "agreed.pdf").await;
        allow(&env, person, false).await;
    }
    heard(&env).await;
    let start = since(&env, env.bob, None).await;
    let new = own_file(&env, env.bob, "new.pdf").await;

    bob_goes_while_the_feed_waits(&env, env.ada, now() + 2 * MINUTE).await;

    bob_hears_only_of(&env, &[new], &start.cursor).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn somebody_disabled_during_a_comparison_loses_no_file() {
    let env = Env::new().await;
    own_file(&env, env.bob, "agreed.pdf").await;
    let given = now();
    allow(&env, env.bob, false).await;
    heard_at(&env, given + DAY - MINUTE / 2).await;
    let start = since(&env, env.bob, None).await;

    bob_goes_while_the_feed_waits(&env, env.bob, given + DAY + MINUTE / 4).await;

    bob_hears_only_of(&env, &[], &start.cursor).await;
}
