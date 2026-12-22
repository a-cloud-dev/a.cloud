use laravel::testing::prelude::*;
use serde_json::json;

use crate::mail_web::world::{post_json, setup};

async fn badge(app: &Application, who: &app::support::Account) -> i64 {
    let html = app
        .get("/mail")
        .acting_as(who)
        .await
        .text()
        .replace("&quot;", "\"");
    let at = html.find("\"version\":\"").expect("version") + 11;
    let version = html[at..].split('"').next().expect("value").to_owned();
    let reply = app
        .get("/mail")
        .acting_as(who)
        .header("x-inertia", "true")
        .header("x-inertia-version", version)
        .header("x-inertia-partial-component", "mail/Mail")
        .header("x-inertia-partial-data", "badges")
        .await;
    reply.assert_ok();
    reply.json()["props"]["badges"]["mail"]
        .as_i64()
        .expect("badge")
}

#[laravel::test(app = crate::support::app)]
async fn the_launcher_badge_counts_unread_mail_of_the_person_only(app: Application) {
    let s = setup(&app).await;
    assert_eq!(badge(&app, &s.alice).await, 1);
    assert_eq!(badge(&app, &s.bob).await, 0);
    let seen = json!({ "mailboxId": s.inbox, "uids": [s.uid], "threadId": null, "flag": "seen", "value": true });
    post_json(&app, &s.alice, "/mail/messages/flags", seen)
        .await
        .assert_no_content();
    assert_eq!(badge(&app, &s.alice).await, 0);
}

#[laravel::test(app = crate::support::app)]
async fn arriving_mail_notifies_the_recipient_with_a_link_to_the_conversation(app: Application) {
    let s = setup(&app).await;
    let mine = s
        .cloud
        .notifications
        .list(s.alice.user.id, 10)
        .await
        .expect("list");
    assert!(mine.iter().any(|note| {
        note.app == "mail"
            && note
                .href
                .as_deref()
                .is_some_and(|link| link.contains(&format!("thread={}", s.thread)))
    }));
    let theirs = s
        .cloud
        .notifications
        .list(s.bob.user.id, 10)
        .await
        .expect("list");
    assert!(theirs.iter().all(|note| note.app != "mail"));
}
