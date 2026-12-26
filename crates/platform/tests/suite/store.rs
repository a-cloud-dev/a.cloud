use acloud_core::testing::plugin_sql as stmt;
use acloud_runtime::Limits;
use acloud_store::Limits as StoreLimits;

use crate::harness::{Env, NOTES, OTHER};

#[tokio::test(flavor = "multi_thread")]
async fn typed_values_go_in_and_come_out() {
    let env = Env::migrated().await;

    let lines = env
        .notes(&[
            &["x", stmt::ADD_NOTE, "t:first"],
            &["q", stmt::NOTE_BY_ID, "i:1"],
            &[
                "q",
                stmt::CAST_TYPED,
                "u:01890a5d-ac96-774b-bcce-b302099a8057",
                "j:{\"a\":1}",
                "n",
            ],
            &["q", stmt::NUMERIC_LITERALS],
        ])
        .await;

    assert_eq!(
        lines,
        [
            "ok:1",
            "ok:1|first",
            "ok:01890a5d-ac96-774b-bcce-b302099a8057|{\"a\": 1}|null",
            "ok:12345.6700|-0.0005|100000000",
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tenant_sees_and_changes_only_its_own_rows() {
    let env = Env::migrated().await;
    env.notes(&[&["x", stmt::ADD_NOTE, "t:main only"]]).await;

    let beta = env
        .run(
            NOTES,
            env.ada,
            "beta",
            &[
                &["q", stmt::UNORDERED_TITLES],
                &["x", stmt::TAKE_TITLES],
                &["x", stmt::DELETE_NOTES],
                &["x", stmt::PLANT_IN_MAIN],
                &["x", stmt::ADD_NOTE, "t:beta only"],
            ],
        )
        .await;

    assert_eq!(beta[..3], ["ok:", "ok:0", "ok:0"]);
    assert_eq!(beta[3], "err:denied:");
    assert_eq!(env.titles("main").await, "ok:main only");
    assert_eq!(env.titles("beta").await, "ok:beta only");
}

#[tokio::test(flavor = "multi_thread")]
async fn each_plugin_has_its_own_store() {
    let env = Env::migrated().await;
    env.notes(&[&["x", stmt::ADD_NOTE, "t:private"]]).await;
    let read: &[&[&str]] = &[&["q", stmt::UNORDERED_TITLES]];

    let without = env.run(OTHER, env.ada, "main", read).await;
    env.migrate(OTHER).await;
    let with = env.run(OTHER, env.ada, "main", read).await;

    assert!(without[0].starts_with("err:invalid:"), "{without:?}");
    assert_eq!(with, ["ok:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn refusals_and_errors_name_nothing_of_the_host() {
    let env = Env::migrated().await;

    let lines = env
        .notes(&[
            &["q", stmt::SELECT_USERS],
            &["q", stmt::SELECT_PUBLIC_USERS],
            &["q", stmt::SET_SEARCH_PATH],
            &["q", "NOTIFY x"],
            &["x", stmt::ADD_NOTE, "n"],
            &["q", stmt::MISSING_COLUMN],
            &["q", stmt::DIVIDE_BY_ZERO],
        ])
        .await;

    for line in &lines {
        assert!(line.starts_with("err:"), "{lines:?}");
        for hidden in ["plg_", "acl_", "public", "search_path", "relation"] {
            let found = line.contains(hidden) && !line.contains("statement refused");
            assert!(!found, "{line}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn results_and_storage_are_limited() {
    let limits = StoreLimits {
        max_rows: 3,
        max_result_bytes: 1000,
        max_stored_bytes: 1,
        ..StoreLimits::default()
    };
    let env = Env::with(limits, Limits::default()).await;
    env.migrate(NOTES).await;
    let long = format!("t:{}", "x".repeat(2000));

    let lines = env
        .notes(&[
            &["q", stmt::CAST_TEXT, &long],
            &[
                "q",
                "WITH n AS (SELECT 1 AS a UNION ALL SELECT 2 UNION ALL SELECT 3
                  UNION ALL SELECT 4) SELECT a FROM n",
            ],
            &["x", stmt::ADD_NOTE, "t:no room"],
            &["x", stmt::DELETE_NOTES],
        ])
        .await;

    assert!(lines[0].starts_with("err:limit:"), "{lines:?}");
    assert!(lines[1].starts_with("err:limit:"), "{lines:?}");
    assert!(lines[2].starts_with("err:limit:"), "{lines:?}");
    assert_eq!(lines[3], "ok:0");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_statement_that_runs_too_long_is_stopped() {
    let limits = StoreLimits {
        statement_timeout: std::time::Duration::from_millis(200),
        ..StoreLimits::default()
    };
    let env = Env::with(limits, Limits::default()).await;
    env.migrate(NOTES).await;
    let slow = "WITH RECURSIVE n AS (SELECT 1 AS a UNION ALL SELECT a + 1 FROM n
        WHERE a < 100000000) SELECT count(*) FROM n";

    let lines = env.notes(&[&["q", slow], &["q", stmt::ONE]]).await;

    assert!(lines[0].starts_with("err:limit:"), "{lines:?}");
    assert_eq!(lines[1], "ok:1");
}
