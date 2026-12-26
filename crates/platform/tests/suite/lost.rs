use std::time::Duration;

use acloud_core::capabilities::CapabilityError;
use acloud_core::testing::plugin_sql as stmt;
use acloud_core::testing::plugin_store as store;
use acloud_platform::LiveFeeds;
use acloud_platform::PlatformTransaction;
use acloud_platform::now_millis;
use acloud_runtime::Limits;
use acloud_store::{Error, Limits as StoreLimits, Mode, Session, Value};

use crate::harness::{Env, NOTES};
use crate::lists::acting;

fn small_results() -> StoreLimits {
    StoreLimits {
        max_result_bytes: 1000,
        ..StoreLimits::default()
    }
}

async fn settled(env: &Env) {
    for _ in 0..100 {
        if store::busy_plugin_connections(&env.cloud.db).await.unwrap() == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("a plugin connection stayed busy");
}

async fn a_read_that_loses_the_transaction(statement: &str, parameters: &[&str]) {
    let env = Env::with(small_results(), Limits::default()).await;
    env.migrate(NOTES).await;
    let read: Vec<&str> = ["q", statement]
        .into_iter()
        .chain(parameters.iter().copied())
        .collect();

    let lines = env
        .notes(&[
            &["begin"],
            &["x", stmt::ADD_NOTE, "t:first"],
            &read,
            &["x", stmt::ADD_NOTE, "t:second"],
            &["commit"],
            &["commit"],
            &["begin"],
            &["rollback"],
            &["begin"],
            &["x", stmt::ADD_NOTE, "t:after"],
            &["commit"],
        ])
        .await;

    assert!(lines[2].starts_with("err:limit:"), "{lines:?}");
    for refused in 3..6 {
        assert!(lines[refused].starts_with("err:conflict:"), "{lines:?}");
    }
    assert!(lines[6].starts_with("err:invalid:"), "{lines:?}");
    assert_eq!(&lines[7..], ["ok:", "ok:", "ok:1", "ok:"]);
    settled(&env).await;
    assert_eq!(env.titles("main").await, "ok:after");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_result_that_is_too_large_loses_the_whole_transaction() {
    let long = format!("t:{}", "x".repeat(2000));

    a_read_that_loses_the_transaction(stmt::CAST_TEXT, &[&long]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_result_that_is_cut_off_loses_the_whole_transaction() {
    a_read_that_loses_the_transaction(stmt::HUGE_VALUE, &[]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_left_open_lost_transaction_ends_with_the_call() {
    let env = Env::with(small_results(), Limits::default()).await;
    env.migrate(NOTES).await;

    env.notes(&[
        &["begin"],
        &["x", stmt::ADD_NOTE, "t:first"],
        &["q", stmt::HUGE_VALUE],
    ])
    .await;

    settled(&env).await;
    assert_eq!(env.titles("main").await, "ok:");
}

fn is_conflict<T>(outcome: Result<T, impl Into<CapabilityError>>) -> bool {
    matches!(
        outcome.map_err(Into::into),
        Err(CapabilityError::Conflict(_))
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_transaction_sends_none_of_its_effects() {
    let env = Env::with(small_results(), Limits::default()).await;
    env.migrate(NOTES).await;
    let invocation = acting(&env, env.ada, "main");
    let following = LiveFeeds::new(&env.cloud)
        .changes
        .follow(now_millis())
        .await;
    let mut changes = following.unwrap().changes;
    let mut transaction = PlatformTransaction::new(
        env.capabilities.clone(),
        invocation.clone(),
        env.sql
            .session(&invocation.plugin, &invocation.tenant, Mode::Write),
    );

    transaction.begin().await.unwrap();
    transaction.changed("page", "lost").await.unwrap();
    assert!(transaction.query(stmt::HUGE_VALUE, &[]).await.is_err());
    transaction.changed("page", "later").await.unwrap();
    assert!(transaction.is_open());
    assert!(is_conflict(transaction.commit().await));
    assert!(is_conflict(transaction.commit().await));
    transaction.rollback().await.unwrap();
    transaction.begin().await.unwrap();
    transaction.changed("page", "kept").await.unwrap();
    transaction.commit().await.unwrap();

    let told = tokio::time::timeout(Duration::from_secs(10), changes.recv())
        .await
        .expect("a change in time")
        .expect("an open channel")
        .expect("a change, not a lost connection");
    assert_eq!(told.subject.id, "kept");
}

async fn add(session: &mut Session, title: &str) -> Result<(), Error> {
    let title = [Value::Text(title.to_owned())];
    session.query(stmt::ADD_NOTE, &title).await.map(drop)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_statement_given_up_on_loses_the_transaction() {
    let env = Env::migrated().await;
    env.notes(&[&["x", stmt::ADD_NOTE, "t:held"]]).await;
    let invocation = acting(&env, env.ada, "main");
    let mut holder = env
        .sql
        .session(&invocation.plugin, &invocation.tenant, Mode::Write);
    let mut waiter = env
        .sql
        .session(&invocation.plugin, &invocation.tenant, Mode::Write);
    holder.begin().await.unwrap();
    holder.query(stmt::TAKE_TITLES, &[]).await.unwrap();
    waiter.begin().await.unwrap();
    add(&mut waiter, "first").await.unwrap();

    let blocked = tokio::time::timeout(
        Duration::from_millis(300),
        waiter.query(stmt::TAKE_TITLES, &[]),
    )
    .await;

    assert!(blocked.is_err(), "the statement was not waiting");
    assert!(waiter.holds_transaction());
    assert!(is_conflict(add(&mut waiter, "second").await));
    assert!(is_conflict(waiter.commit().await));
    waiter.rollback().await.unwrap();
    holder.rollback().await.unwrap();
    waiter.begin().await.unwrap();
    add(&mut waiter, "after").await.unwrap();
    waiter.commit().await.unwrap();
    waiter.close().await;
    settled(&env).await;
    assert_eq!(env.titles("main").await, "ok:held;after");
}
