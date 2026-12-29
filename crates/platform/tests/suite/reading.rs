use std::time::Duration;

use acloud_core::testing::plugin_sql as stmt;

use crate::harness::{Env, NOTES};

async fn reading(env: &Env, steps: &[&[&str]]) -> Vec<String> {
    let mut call = env.invocation(NOTES, env.ada, "main", steps);
    call.caller.read_only = true;
    env.call(call, Duration::from_secs(20)).await.unwrap()
}

fn assert_denied(lines: &[String]) {
    for line in lines {
        assert!(line.starts_with("err:denied"), "{lines:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_that_only_reads_sees_everything_the_caller_sees() {
    let env = Env::migrated().await;
    env.notes(&[&["x", stmt::ADD_NOTE, "t:one"], &["register", "page", "p1"]])
        .await;

    let lines = reading(
        &env,
        &[
            &["q", stmt::ALL_NOTES],
            &["begin"],
            &["q", stmt::ALL_NOTES],
            &["commit"],
            &["mine", NOTES, "page", "p1"],
            &["whoami"],
        ],
    )
    .await;

    assert!(
        lines.iter().all(|line| line.starts_with("ok:")),
        "{lines:?}"
    );
    assert_eq!(lines[0], "ok:1|one");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_that_only_reads_changes_nothing_in_the_store() {
    let env = Env::migrated().await;

    let outright = reading(&env, &[&["x", stmt::ADD_NOTE, "t:one"]]).await;
    let through_query = reading(&env, &[&["q", stmt::ADD_NOTE, "t:two"]]).await;
    let lifted = reading(
        &env,
        &[
            &["begin"],
            &["q", stmt::LIFT_READ_ONLY],
            &["q", stmt::ADD_NOTE, "t:three"],
            &["commit"],
        ],
    )
    .await;

    assert_denied(&outright);
    assert_denied(&through_query);
    assert!(lifted[2].starts_with("err:"), "{lifted:?}");
    assert_eq!(env.notes(&[&["q", stmt::ALL_NOTES]]).await, ["ok:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_that_only_reads_has_no_effect_elsewhere() {
    let env = Env::migrated().await;
    env.notes(&[&["register", "page", "p1"]]).await;
    let bob = env.bob.to_string();

    let lines = reading(
        &env,
        &[
            &["register", "page", "p2"],
            &["grant", "page", "p1", &bob, "read"],
            &["unregister", "page", "p1"],
            &["enqueue", "digest", "1", "a", ""],
            &["publish", "note.added", "page", "p1"],
            &["notify", "shared", "p1", "k", &bob],
            &["changed", "p1"],
            &["index", "i1", "p1", "Title"],
            &["secret-set", "key", "value", "api.example.test"],
            &["secret-set-mine", "key", "value", "api.example.test"],
            &["upload", "a.txt", "text"],
            &["http", "post", "https://api.example.test/", "", "0"],
        ],
    )
    .await;

    assert_denied(&lines);
}
