use crate::collections::card;
use crate::harness::Env;

#[tokio::test(flavor = "multi_thread")]
async fn many_new_contacts_are_added_together_or_not_at_all() {
    let env = Env::new().await;
    let work = env.done(env.ada, &["mkcol", "Work"]).await;
    let [a, b, c] = ["a", "b", "c"].map(|uid| card(uid, &format!("Person {uid}"), "Team,Travel"));

    let added = env.done(env.ada, &["add-all", &work, &a, &b]).await;
    assert_eq!(added.matches('=').count(), 2, "{added}");
    let refused = env.as_user(env.ada, &["add-all", &work, &c, &a]).await;
    let twice = env.as_user(env.ada, &["add-all", &work, &c, &c]).await;

    assert!(refused.contains("changed"), "{refused}");
    assert!(twice.contains("changed"), "{twice}");
    let kept = env.done(env.ada, &["objects", &work, "-", "10"]).await;
    assert_eq!(kept, "a|Person a,b|Person b;-");
    let labels = env.done(env.ada, &["cats", &work]).await;
    assert_eq!(labels, "Team=2,Travel=2");
    let changes = env.done(env.ada, &["sync", &work, "-", "10"]).await;
    assert!(changes.starts_with("a|Person a,b|Person b;"), "{changes}");
}
