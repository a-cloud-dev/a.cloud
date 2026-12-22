#![expect(clippy::expect_used)]

use crate::chat;
use crate::support;
use chat::{group, say, trio};
use laravel::testing::prelude::*;
use serde_json::json;

async fn titles(app: &Application, user: i64) -> Vec<(String, String)> {
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    cloud
        .notifications
        .list(user, 50)
        .await
        .expect("list")
        .into_iter()
        .filter(|found| found.app == "chat")
        .map(|found| (found.kind, found.title))
        .collect()
}

#[laravel::test(app = support::app)]
async fn mentions_reach_the_bell_but_plain_room_messages_do_not(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    chat::say(&app, &alice, &room, json!({ "body": "just chatting" })).await;
    assert!(titles(&app, bob.user.id).await.is_empty());
    let mention = json!({ "body": "bob, please look", "mentions": ["@bob:localhost"] });
    say(&app, &alice, &room, mention).await;
    let found = titles(&app, bob.user.id).await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "mention");
    assert_eq!(found[0].1, "alice: bob, please look");
    assert!(titles(&app, alice.user.id).await.is_empty());
}

#[laravel::test(app = support::app)]
async fn direct_messages_reach_the_bell_and_open_the_room(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let made = app
        .post("/chat/rooms")
        .acting_as(&alice)
        .json(json!({ "members": ["bob"], "direct": true }))
        .await;
    let room = made
        .header("location")
        .expect("location")
        .trim_start_matches("/chat/")
        .to_owned();
    app.post(format!("/chat/rooms/{room}/join"))
        .acting_as(&bob)
        .await
        .assert_redirect();
    say(&app, &alice, &room, json!({ "body": "hello" })).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let all = cloud
        .notifications
        .list(bob.user.id, 10)
        .await
        .expect("list");
    let note = all
        .iter()
        .find(|found| found.app == "chat")
        .expect("chat note");
    assert_eq!(note.kind, "direct");
    assert!(
        note.href
            .as_deref()
            .expect("href")
            .starts_with(&format!("/chat/{room}"))
    );
}

#[laravel::test(app = support::app)]
async fn a_muted_room_stays_out_of_the_bell(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    app.put(format!("/chat/rooms/{room}/notifications"))
        .acting_as(&bob)
        .json(json!({ "mode": "mute" }))
        .await
        .assert_redirect();
    let mention = json!({ "body": "bob?", "mentions": ["@bob:localhost"] });
    say(&app, &alice, &room, mention).await;
    assert!(titles(&app, bob.user.id).await.is_empty());
}
