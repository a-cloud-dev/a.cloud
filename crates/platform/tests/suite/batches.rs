use crate::harness::Env;

fn event(uid: &str, people: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260310T090000Z\r\nDTEND:20260310T100000Z\r\nCATEGORIES:Work,Travel\r\nSUMMARY:Event {uid}\r\n{people}END:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn many_new_events_are_added_together_or_not_at_all() {
    let env = Env::new().await;
    let work = env.done(env.ada, &["mkcol", "calendar", "Work"]).await;
    let (a, b, c) = (event("a", ""), event("b", ""), event("c", ""));

    let added = env.done(env.ada, &["add-all", &work, &a, &b]).await;
    assert_eq!(added.matches('=').count(), 2, "{added}");
    let refused = env.as_user(env.ada, &["add-all", &work, &c, &a]).await;
    let twice = env.as_user(env.ada, &["add-all", &work, &c, &c]).await;

    assert!(refused.contains("changed"), "{refused}");
    assert!(twice.contains("changed"), "{twice}");
    let kept = env.done(env.ada, &["objects", &work, "-", "10"]).await;
    assert!(kept.contains("a|full|Event a,b|full|Event b"), "{kept}");
    assert!(!kept.contains("Event c"), "{kept}");
    let labels = env.done(env.ada, &["cats", &work]).await;
    assert_eq!(labels, "Travel=2,Work=2");
    let changes = env.done(env.ada, &["sync", &work, "-", "10"]).await;
    assert!(
        changes.contains("a|full") && changes.contains("b|full"),
        "{changes}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_events_added_quietly_invite_nobody() {
    let env = Env::new().await;
    let work = env.done(env.ada, &["mkcol", "calendar", "Work"]).await;
    let people = "ORGANIZER;CN=Ada:principal:principals/users/ada\r\nATTENDEE;CN=Bob;PARTSTAT=NEEDS-ACTION:principal:principals/users/bob\r\nRRULE:FREQ=YEARLY\r\n";

    env.done(env.ada, &["add-quietly", &work, &event("quiet", people)])
        .await;
    assert_eq!(env.done(env.bob, &["invitations"]).await, "");
    env.done(env.ada, &["add-all", &work, &event("loud", people)])
        .await;

    let waiting = env.done(env.bob, &["invitations"]).await;
    assert!(waiting.contains("/loud|"), "{waiting}");
    assert!(!waiting.contains("quiet"), "{waiting}");
}
