use acloud_core::testing::plugin_sql as stmt;
use acloud_core::testing::plugin_store as store;
use std::time::Duration;

use acloud_runtime::{Budget, Error};
use tokio_util::sync::CancellationToken;

use crate::harness::{Audit, Env, NOTES};

async fn settled(env: &Env) {
    for _ in 0..100 {
        if store::busy_plugin_connections(&env.cloud.db).await.unwrap() == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("a plugin connection stayed busy");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transaction_lasts_no_longer_than_its_invocation() {
    let env = Env::migrated().await;

    env.notes(&[&["begin"], &["x", stmt::ADD_NOTE, "t:kept"], &["commit"]])
        .await;
    env.notes(&[
        &["begin"],
        &["x", stmt::ADD_NOTE, "t:rolled back"],
        &["rollback"],
    ])
    .await;
    env.notes(&[&["begin"], &["x", stmt::ADD_NOTE, "t:left open"]])
        .await;

    settled(&env).await;
    assert_eq!(env.titles("main").await, "ok:kept");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_statement_spoils_the_transaction() {
    let env = Env::migrated().await;

    let lines = env
        .notes(&[
            &["begin"],
            &["x", stmt::ADD_NOTE, "t:first"],
            &["q", stmt::DIVIDE_BY_ZERO],
            &["x", stmt::ADD_NOTE, "t:second"],
            &["commit"],
            &["commit"],
        ])
        .await;

    assert!(lines[3].starts_with("err:conflict:"), "{lines:?}");
    assert!(lines[4].starts_with("err:conflict:"), "{lines:?}");
    assert!(lines[5].starts_with("err:invalid:"), "{lines:?}");
    assert_eq!(env.titles("main").await, "ok:");
}

#[tokio::test(flavor = "multi_thread")]
async fn trap_and_deadline_roll_back() {
    let env = Env::migrated().await;

    for last in ["trap", "spin"] {
        let steps: &[&[&str]] = &[&["begin"], &["x", stmt::ADD_NOTE, "t:lost"], &[last]];
        let call = env.invocation(NOTES, env.ada, "main", steps);
        let outcome = env.call(call, Duration::from_secs(2)).await;
        assert!(outcome.is_err(), "{last}: {outcome:?}");
    }

    settled(&env).await;
    assert_eq!(env.titles("main").await, "ok:");
}

fn begun(audit: &Audit) -> usize {
    audit
        .hops
        .lock()
        .unwrap()
        .iter()
        .filter(|hop| hop.request.function == "begin" && hop.outcome.is_ok())
        .count()
}

#[tokio::test(flavor = "multi_thread")]
async fn two_hundred_cancelled_calls_leave_no_connection_behind() {
    let env = Env::migrated().await;
    let steps: &[&[&str]] = &[&["begin"], &["x", stmt::ADD_NOTE, "t:lost"], &["spin"]];

    for round in 0..200_u64 {
        let token = CancellationToken::new();
        let budget = Budget {
            timeout: Duration::from_secs(10),
            fuel: 2_000_000_000,
            value_bytes: None,
        };
        let call = env.invocation(NOTES, env.ada, "main", steps);
        let cancel = token.clone();
        let audit = env.audit.clone();
        let begun_before = begun(&audit);
        let canceller = tokio::spawn(async move {
            if round % 2 == 1 {
                for _ in 0..5_000 {
                    if begun(&audit) > begun_before {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            }
            tokio::time::sleep(Duration::from_millis(round % 25)).await;
            cancel.cancel();
        });
        let outcome = env.runtime.invoke(call, budget, token).await;
        assert!(
            matches!(outcome, Err(Error::Cancelled | Error::Budget(_))),
            "{outcome:?}"
        );
        canceller.await.unwrap();
    }

    settled(&env).await;
    let opened = begun(&env.audit);
    assert!(opened >= 100, "only {opened} calls opened a transaction");
    let (size, idle) = env.sql.open_connections(NOTES, "main");
    assert!(size <= 4 && idle as u32 == size, "{size} open, {idle} idle");
    assert_eq!(env.titles("main").await, "ok:");
    env.notes(&[&["x", stmt::ADD_NOTE, "t:after"]]).await;
    assert_eq!(env.titles("main").await, "ok:after");
}
