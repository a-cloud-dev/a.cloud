use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use acloud_core::testing::plugin_sql as stmt;
use acloud_platform::{Claim, Work};

use crate::harness::{Env, OTHER, SCOPE};

const FAILS: &[&str] = &["q", stmt::DIVIDE_BY_ZERO];

async fn jobs(env: &Env) -> Vec<String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_micros();
    let later = i64::try_from(now).unwrap() + 3_600_000_000;
    env.capabilities.prepare_work(SCOPE, later).await.unwrap();
    let claim = Claim {
        by: "worker-test",
        now: later,
        running: &BTreeMap::new(),
        per_plugin: 100,
        limit: 100,
        helped: &[],
    };
    let mut inputs: Vec<String> = env
        .capabilities
        .work
        .claim(SCOPE, claim)
        .await
        .unwrap()
        .into_iter()
        .filter_map(|one| match one.work {
            Work::Job { input } => Some(input),
            _ => None,
        })
        .collect();
    inputs.sort();
    inputs
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_that_failed_is_undone_and_the_rest_is_kept() {
    let env = Env::migrated().await;

    let lines = env
        .notes(&[
            &["begin"],
            &["x", stmt::ADD_NOTE, "t:before"],
            &["enqueue", "digest", "1", "a", ""],
            &["savepoint"],
            &["x", stmt::ADD_NOTE, "t:inside"],
            &["enqueue", "digest", "2", "b", ""],
            &["cancel", "digest", "a"],
            FAILS,
            &["back"],
            &["x", stmt::ADD_NOTE, "t:after"],
            &["commit"],
            &["q", stmt::ALL_NOTES],
        ])
        .await;

    assert!(lines[7].starts_with("err:"), "{lines:?}");
    assert_eq!(lines[8..11], ["ok:", "ok:1", "ok:"]);
    assert!(
        lines[11].contains("before") && lines[11].contains("after"),
        "{lines:?}"
    );
    assert!(!lines[11].contains("inside"), "{lines:?}");
    assert_eq!(jobs(&env).await, ["1"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn releasing_keeps_a_good_part_and_undoes_a_failed_one() {
    let env = Env::migrated().await;

    let lines = env
        .notes(&[
            &["begin"],
            &["savepoint"],
            &["x", stmt::ADD_NOTE, "t:outer"],
            &["savepoint"],
            &["x", stmt::ADD_NOTE, "t:inner"],
            FAILS,
            &["release"],
            &["release"],
            &["release"],
            &["commit"],
            &["q", stmt::ALL_NOTES],
        ])
        .await;

    assert!(lines[6].starts_with("err:conflict:"), "{lines:?}");
    assert_eq!(lines[7], "ok:");
    assert!(lines[8].starts_with("err:invalid:"), "{lines:?}");
    assert!(
        lines[10].contains("outer") && !lines[10].contains("inner"),
        "{lines:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn savepoints_need_a_transaction_and_stop_at_sixteen() {
    let env = Env::migrated().await;
    let mut steps: Vec<&[&str]> = vec![&["savepoint"], &["back"], &["begin"]];
    steps.extend(std::iter::repeat_n(&["savepoint"] as &[&str], 17));
    steps.push(&["commit"]);

    let lines = env.notes(&steps).await;

    assert!(lines[0].starts_with("err:invalid:"), "{lines:?}");
    assert!(lines[1].starts_with("err:invalid:"), "{lines:?}");
    assert!(lines[18].starts_with("ok:"), "{lines:?}");
    assert!(lines[19].starts_with("err:limit:"), "{lines:?}");
    assert_eq!(lines[20], "ok:");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_without_a_store_drops_what_it_did_after_the_savepoint() {
    let env = Env::new().await;

    let lines = env
        .run(
            OTHER,
            env.ada,
            "main",
            &[
                &["begin"],
                &["enqueue", "digest", "1", "a", ""],
                &["savepoint"],
                &["enqueue", "digest", "2", "b", ""],
                &["back"],
                &["commit"],
            ],
        )
        .await;

    assert_eq!(lines, ["ok:"; 6]);
    assert_eq!(jobs(&env).await, ["1"]);
}
