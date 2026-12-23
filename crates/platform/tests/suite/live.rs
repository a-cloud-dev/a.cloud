use std::sync::Arc;
use std::time::Duration;

use acloud_core::capabilities::{LiveChange, LiveSubject, Watcher, now_millis};
use tokio::sync::broadcast::Receiver;

use crate::harness::{Env, NOTES};

async fn next(changes: &mut Receiver<Option<Arc<LiveChange>>>) -> (String, String, String) {
    let change = tokio::time::timeout(Duration::from_secs(10), changes.recv())
        .await
        .expect("a change in time")
        .expect("an open channel")
        .expect("a change, not a lost connection");
    let LiveSubject { kind, id } = &change.subject;
    (
        change.tenant.clone(),
        change.plugin.clone(),
        format!("{kind}:{id}"),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_is_told_when_the_transaction_commits_and_not_when_it_is_undone() {
    let env = Env::new().await;
    let following = env.cloud.plugin_changes.follow(now_millis()).await;
    let mut changes = following.unwrap().changes;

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

#[tokio::test(flavor = "multi_thread")]
async fn a_change_reaches_only_who_still_holds_a_right_on_the_thing() {
    let env = Env::new().await;
    env.notes(&[&["register", "page", "mine"]]).await;
    let may = async |user: i64, id: &str| {
        let watcher = Watcher {
            tenant: "main",
            plugin: NOTES,
            user,
        };
        let subject = LiveSubject {
            kind: "page".to_owned(),
            id: id.to_owned(),
        };
        env.capabilities.may_watch(watcher, &subject).await.unwrap()
    };

    assert!(may(env.ada, "mine").await);
    assert!(!may(env.bob, "mine").await);
    assert!(may(env.bob, "a list that is no registered thing").await);

    let bob = env.bob.to_string();
    env.notes(&[&["grant", "page", "mine", &bob, "read"]]).await;
    assert!(may(env.bob, "mine").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_reaches_a_live_document_with_the_rights_of_the_person() {
    let env = Env::new().await;
    env.notes(&[&["register", "page", "mine"]]).await;

    let lines = env
        .notes(&[
            &["seed", "mine", "first"],
            &["seed", "mine", "second"],
            &["read-live", "mine"],
            &["revert", "mine"],
            &["seed", "stranger", "text"],
            &["clear", "mine"],
            &["read-live", "mine"],
        ])
        .await;

    let ada = env.ada;
    assert_eq!(lines[0], "ok:true");
    assert_eq!(lines[1], "ok:false");
    assert_eq!(lines[2], format!("ok:1:1:first:{ada}"));
    assert_eq!(lines[3], "ok:false");
    assert!(lines[4].starts_with("err:denied"), "{}", lines[4]);
    assert_eq!(lines[6], "ok:2:2::");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_of_a_calendar_reaches_only_who_still_has_it() {
    let env = Env::new().await;
    let calendar = env.own("calendar").await;
    let may = async |user: i64| {
        let watcher = Watcher {
            tenant: "main",
            plugin: NOTES,
            user,
        };
        let subject = LiveSubject {
            kind: "calendar".to_owned(),
            id: calendar.clone(),
        };
        env.capabilities.may_watch(watcher, &subject).await.unwrap()
    };
    assert!(may(env.ada).await);
    assert!(!may(env.bob).await);

    let share = env.give_bob(&calendar, "busy").await;
    assert!(may(env.bob).await);

    env.done(env.ada, &["revoke", &calendar, &share]).await;
    assert!(!may(env.bob).await);
}
