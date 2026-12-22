use acloud_core::capabilities::sql::SqlLimits;
use acloud_runtime::Limits;

use crate::harness::{Env, NOTES, OTHER};

const ADD: &str = "INSERT INTO notes (title) VALUES ($1)";

#[tokio::test(flavor = "multi_thread")]
async fn typed_values_go_in_and_come_out() {
    let env = Env::migrated().await;

    let lines = env
        .notes(&[
            &["x", ADD, "t:first"],
            &["q", "SELECT id, title FROM notes WHERE id = $1", "i:1"],
            &[
                "q",
                "SELECT CAST($1 AS uuid), $2::jsonb, CAST($3 AS text)",
                "u:01890a5d-ac96-774b-bcce-b302099a8057",
                "j:{\"a\":1}",
                "n",
            ],
            &[
                "q",
                "SELECT 12345.6700, -0.0005, CAST(100000000 AS numeric)",
            ],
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
    env.notes(&[&["x", ADD, "t:main only"]]).await;

    let beta = env
        .run(
            NOTES,
            env.ada,
            "beta",
            &[
                &["q", "SELECT title FROM notes"],
                &["x", "UPDATE notes SET title = 'taken'"],
                &["x", "DELETE FROM notes"],
                &[
                    "x",
                    "INSERT INTO notes (tenant, title) VALUES ('main', 'planted')",
                ],
                &["x", ADD, "t:beta only"],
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
    env.notes(&[&["x", ADD, "t:private"]]).await;
    let read: &[&[&str]] = &[&["q", "SELECT title FROM notes"]];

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
            &["q", "SELECT * FROM users"],
            &["q", "SELECT * FROM public.users"],
            &["q", "SELECT set_config('search_path', 'public', false)"],
            &["q", "NOTIFY x"],
            &["x", ADD, "n"],
            &["q", "SELECT missing FROM notes"],
            &["q", "SELECT 1 / 0"],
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
    let limits = SqlLimits {
        max_rows: 3,
        max_result_bytes: 1000,
        max_stored_bytes: 1,
        ..SqlLimits::default()
    };
    let env = Env::with(limits, Limits::default()).await;
    env.migrate(NOTES).await;
    let long = format!("t:{}", "x".repeat(2000));

    let lines = env
        .notes(&[
            &["q", "SELECT CAST($1 AS text)", &long],
            &[
                "q",
                "WITH n AS (SELECT 1 AS a UNION ALL SELECT 2 UNION ALL SELECT 3
                  UNION ALL SELECT 4) SELECT a FROM n",
            ],
            &["x", ADD, "t:no room"],
            &["x", "DELETE FROM notes"],
        ])
        .await;

    assert!(lines[0].starts_with("err:limit:"), "{lines:?}");
    assert!(lines[1].starts_with("err:limit:"), "{lines:?}");
    assert!(lines[2].starts_with("err:limit:"), "{lines:?}");
    assert_eq!(lines[3], "ok:0");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_statement_that_runs_too_long_is_stopped() {
    let limits = SqlLimits {
        statement_timeout: std::time::Duration::from_millis(200),
        ..SqlLimits::default()
    };
    let env = Env::with(limits, Limits::default()).await;
    env.migrate(NOTES).await;
    let slow = "WITH RECURSIVE n AS (SELECT 1 AS a UNION ALL SELECT a + 1 FROM n
        WHERE a < 100000000) SELECT count(*) FROM n";

    let lines = env.notes(&[&["q", slow], &["q", "SELECT 1"]]).await;

    assert!(lines[0].starts_with("err:limit:"), "{lines:?}");
    assert_eq!(lines[1], "ok:1");
}
