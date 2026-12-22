use crate::harness::{Env, NOTES, OTHER};

fn id_of(line: &str) -> String {
    let shown = line.strip_prefix("ok:").unwrap_or_else(|| panic!("{line}"));
    shown.split(' ').next().unwrap().to_owned()
}

async fn uploaded(env: &Env) -> String {
    let upload: &[&str] = &["upload", "a.txt", "hello ", "world"];
    id_of(&env.notes(&[upload]).await[0])
}

#[tokio::test(flavor = "multi_thread")]
async fn a_finished_upload_is_gone_after_the_call_unless_it_is_kept() {
    let env = Env::new().await;

    let gone = uploaded(&env).await;

    assert_eq!(env.notes(&[&["blob", &gone]]).await, ["err:not-found:"]);
}

async fn keep_in_one_call(env: &Env, how: &[&str]) -> Vec<String> {
    let call = env.invocation(
        NOTES,
        env.ada,
        "main",
        &[&["upload", "a.txt", "hello ", "world"], how],
    );
    env.call(call, std::time::Duration::from_secs(20))
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kept_blob_stays_readable_in_parts_until_it_is_released() {
    let env = Env::new().await;
    let lines = keep_in_one_call(&env, &["keep-last"]).await;
    let id = id_of(&lines[0]);
    assert_eq!(lines[0], format!("ok:{id} a.txt text/plain 11"));
    assert_eq!(lines[1], "ok:");

    let lines = env
        .notes(&[
            &["blob", &id],
            &["read", &id, "0", "5"],
            &["read", &id, "6", "100"],
            &["read", &id, "50", "5"],
        ])
        .await;

    assert_eq!(lines[0], format!("ok:{id} a.txt text/plain 11"));
    assert_eq!(lines[1..], ["ok:hello", "ok:world", "ok:"]);
    let other = env
        .run(OTHER, env.ada, "main", &[&["blob", &id], &["release", &id]])
        .await;
    assert_eq!(other, ["err:not-found:", "err:not-found:"]);
    let elsewhere = env.run(NOTES, env.ada, "acme", &[&["blob", &id]]).await;
    assert_eq!(elsewhere, ["err:not-found:"]);
    let released = env.notes(&[&["release", &id], &["blob", &id]]).await;
    assert_eq!(released[1], format!("ok:{id} a.txt text/plain 11"));
    assert_eq!(env.notes(&[&["blob", &id]]).await, ["err:not-found:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn keeping_is_undone_with_the_transaction() {
    let env = Env::new().await;
    let call: &[&[&str]] = &[
        &["upload", "a.txt", "x"],
        &["begin"],
        &["keep-last"],
        &["rollback"],
    ];

    let id = id_of(&env.notes(call).await[0]);

    assert_eq!(env.notes(&[&["blob", &id]]).await, ["err:not-found:"]);
}
