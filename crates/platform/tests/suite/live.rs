use std::time::Duration;

use acloud_core::capabilities::{LiveChange, LiveSubject};
use tokio::sync::mpsc::Receiver;

use crate::harness::{Env, NOTES};

async fn next(changes: &mut Receiver<LiveChange>) -> (String, String, String) {
    let change = tokio::time::timeout(Duration::from_secs(10), changes.recv())
        .await
        .expect("a change in time")
        .expect("an open channel");
    let LiveSubject { kind, id } = change.subject;
    (change.tenant, change.plugin, format!("{kind}:{id}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_is_told_when_the_transaction_commits_and_not_when_it_is_undone() {
    let env = Env::new().await;
    let mut changes = env.capabilities.live_changes().await.unwrap();

    env.notes(&[&["begin"], &["changed", "undone"], &["rollback"]])
        .await;
    let lines = env
        .notes(&[&["begin"], &["changed", "kept"], &["commit"]])
        .await;
    env.notes(&[&["changed", "direct"]]).await;

    assert_eq!(lines, ["ok:", "ok:", "ok:"]);
    let told = |page: &str| {
        let subject = format!("page:{page}");
        ("main".to_owned(), NOTES.to_owned(), subject)
    };
    assert_eq!(next(&mut changes).await, told("kept"));
    assert_eq!(next(&mut changes).await, told("direct"));
}
