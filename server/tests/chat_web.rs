#![expect(clippy::expect_used)]

use crate::chat;
use crate::support;
use chat::{group, page, say, trio};
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test(app = support::app)]
async fn members_create_a_room_and_see_each_others_messages_in_the_props(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    say(&app, &alice, &room, json!({ "body": "hello bob" })).await;
    let seen = page(&app, &bob, &room).await;
    assert_eq!(seen["room"]["name"], "Team");
    assert_eq!(seen["room"]["topic"], "Plans");
    let last = seen["room"]["messages"]
        .as_array()
        .expect("messages")
        .last()
        .expect("one")
        .clone();
    assert_eq!(last["body"], "hello bob");
    assert_eq!(last["senderName"], "alice");
    assert_eq!(last["own"], false);
    assert_eq!(seen["rooms"][0]["name"], "Team");
}

#[laravel::test(app = support::app)]
async fn a_non_member_never_reads_a_room(app: Application) {
    let (alice, bob, carol) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let id = say(&app, &alice, &room, json!({ "body": "secret plan" })).await;
    app.get(format!("/chat/{room}"))
        .acting_as(&carol)
        .await
        .assert_not_found();
    app.get(format!("/chat/{room}?thread={id}"))
        .acting_as(&carol)
        .await
        .assert_not_found();
    let list = app.get("/chat").acting_as(&carol).await;
    list.assert_ok();
    assert!(!list.text().contains("secret plan"));
    list.assert_inertia()
        .has_count("chat.rooms", 0)
        .has_count("chat.notifications", 0);
    app.post(format!("/chat/rooms/{room}/messages"))
        .acting_as(&carol)
        .json(json!({ "body": "hi" }))
        .await
        .assert_forbidden();
    app.post(format!("/chat/rooms/{room}/read"))
        .acting_as(&carol)
        .json(json!({ "eventId": id }))
        .await
        .assert_not_found();
    app.put(format!("/chat/rooms/{room}/typing"))
        .acting_as(&carol)
        .json(json!({ "typing": true }))
        .await
        .assert_forbidden();
    app.post(format!("/chat/rooms/{room}/members"))
        .acting_as(&carol)
        .json(json!({ "username": "carol" }))
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn people_who_left_stop_reading_new_messages(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    app.post(format!("/chat/rooms/{room}/leave"))
        .acting_as(&bob)
        .await
        .assert_redirect_to("/chat");
    say(&app, &alice, &room, json!({ "body": "after bob left" })).await;
    app.get(format!("/chat/{room}"))
        .acting_as(&bob)
        .await
        .assert_not_found();
}

fn find<'a>(chat: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    chat["room"]["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .find(|message| message["id"] == id)
        .expect("message")
}

#[laravel::test(app = support::app)]
async fn edits_and_replies_show_the_current_text_of_the_message(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let first = say(&app, &alice, &room, json!({ "body": "draft" })).await;
    app.put(format!("/chat/rooms/{room}/messages/{first}"))
        .acting_as(&alice)
        .json(json!({ "body": "final" }))
        .await
        .assert_redirect();
    let answer = say(
        &app,
        &bob,
        &room,
        json!({ "body": "got it", "replyTo": first }),
    )
    .await;
    let seen = page(&app, &alice, &room).await;
    assert_eq!(find(&seen, &first)["body"], "final");
    assert_eq!(find(&seen, &first)["edited"], true);
    assert_eq!(find(&seen, &answer)["replyTo"]["body"], "final");
    assert_eq!(find(&seen, &answer)["replyTo"]["senderName"], "alice");
    app.put(format!("/chat/rooms/{room}/messages/{first}"))
        .acting_as(&bob)
        .json(json!({ "body": "mine now" }))
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn the_same_reaction_twice_takes_it_back(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let first = say(&app, &alice, &room, json!({ "body": "nice" })).await;
    let react = format!("/chat/rooms/{room}/messages/{first}/reactions");
    app.post(&react)
        .acting_as(&bob)
        .json(json!({ "key": "👍" }))
        .await
        .assert_redirect();
    let shown = page(&app, &alice, &room).await;
    let reaction = &find(&shown, &first)["reactions"][0];
    assert_eq!(
        (reaction["key"].as_str(), reaction["count"].as_i64()),
        (Some("👍"), Some(1))
    );
    assert_eq!(reaction["mine"], false);
    app.post(&react)
        .acting_as(&bob)
        .json(json!({ "key": "👍" }))
        .await
        .assert_redirect();
    let toggled = page(&app, &alice, &room).await;
    assert!(
        find(&toggled, &first)["reactions"]
            .as_array()
            .expect("list")
            .is_empty()
    );
}

#[laravel::test(app = support::app)]
async fn only_the_author_may_delete_and_deleted_messages_lose_their_text(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let first = say(&app, &alice, &room, json!({ "body": "oops" })).await;
    let url = format!("/chat/rooms/{room}/messages/{first}");
    app.delete(&url).acting_as(&bob).await.assert_forbidden();
    app.delete(&url).acting_as(&alice).await.assert_redirect();
    let removed = page(&app, &bob, &room).await;
    assert_eq!(find(&removed, &first)["redacted"], true);
    assert_eq!(find(&removed, &first)["body"], "");
}

#[laravel::test(app = support::app)]
async fn threads_collect_their_replies_outside_the_main_timeline(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let root = say(&app, &alice, &room, json!({ "body": "topic" })).await;
    say(
        &app,
        &bob,
        &room,
        json!({ "body": "in thread", "threadRoot": root }),
    )
    .await;
    say(
        &app,
        &alice,
        &room,
        json!({ "body": "second", "threadRoot": root }),
    )
    .await;
    let main = page(&app, &alice, &room).await;
    let shown: Vec<&str> = main["room"]["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .filter_map(|m| m["body"].as_str())
        .collect();
    assert!(shown.contains(&"topic"));
    assert!(!shown.contains(&"in thread"));
    let head = main["room"]["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .find(|m| m["id"] == root)
        .expect("root")
        .clone();
    assert_eq!(head["threadReplies"], 2);
    let opened = app
        .get(format!("/chat/{room}?thread={root}"))
        .acting_as(&bob)
        .await;
    opened
        .assert_inertia()
        .equals("chat.room.thread.root.body", "topic")
        .has_count("chat.room.thread.replies", 2)
        .equals("chat.room.thread.replies.0.body", "in thread");
}

#[laravel::test(app = support::app)]
async fn reading_clears_the_unread_count_and_shows_who_has_seen_a_message(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let id = say(&app, &alice, &room, json!({ "body": "ping" })).await;
    let before = app.get("/chat").acting_as(&bob).await;
    before
        .assert_inertia()
        .equals("chat.rooms.0.unread", 1)
        .equals("chat.rooms.0.preview", "alice: ping");
    app.post(format!("/chat/rooms/{room}/read"))
        .acting_as(&bob)
        .json(json!({ "eventId": id }))
        .await
        .assert_redirect();
    let after = app.get("/chat").acting_as(&bob).await;
    after.assert_inertia().equals("chat.rooms.0.unread", 0);
    let mine = page(&app, &alice, &room).await;
    assert_eq!(mine["room"]["seenBy"], json!(["bob"]));
}

#[laravel::test(app = support::app)]
async fn typing_shows_for_the_others_only(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    app.put(format!("/chat/rooms/{room}/typing"))
        .acting_as(&alice)
        .json(json!({ "typing": true }))
        .await
        .assert_no_content();
    assert_eq!(
        page(&app, &bob, &room).await["room"]["typing"],
        json!(["alice"])
    );
    assert_eq!(page(&app, &alice, &room).await["room"]["typing"], json!([]));
    app.put(format!("/chat/rooms/{room}/typing"))
        .acting_as(&alice)
        .json(json!({ "typing": false }))
        .await
        .assert_no_content();
    assert_eq!(page(&app, &bob, &room).await["room"]["typing"], json!([]));
}

#[laravel::test(app = support::app)]
async fn a_direct_message_is_reused_and_mentions_notify_the_other_person(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let make = || {
        app.post("/chat/rooms")
            .acting_as(&alice)
            .json(json!({ "members": ["bob"], "direct": true }))
    };
    let first = make().await;
    first.assert_redirect();
    let room = first
        .header("location")
        .expect("location")
        .trim_start_matches("/chat/")
        .to_owned();
    app.post(format!("/chat/rooms/{room}/join"))
        .acting_as(&bob)
        .await
        .assert_redirect();
    let second = make().await;
    assert_eq!(second.header("location"), first.header("location"));
    say(
        &app,
        &alice,
        &room,
        json!({ "body": "@bob look", "mentions": ["@bob:localhost"] }),
    )
    .await;
    let seen = app.get("/chat").acting_as(&bob).await;
    seen.assert_inertia()
        .equals("chat.rooms.0.kind", "dm")
        .equals("chat.rooms.0.name", "alice")
        .equals("chat.rooms.0.peer", "alice")
        .equals("chat.notifications.0.senderName", "alice");
    let detail = page(&app, &bob, &room).await;
    assert_eq!(
        detail["room"]["messages"][detail["room"]["messages"].as_array().expect("m").len() - 1]["mentionsMe"],
        true
    );
}

#[laravel::test(app = support::app)]
async fn invitations_wait_in_the_list_until_accepted(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let created = app
        .post("/chat/rooms")
        .acting_as(&alice)
        .json(json!({ "name": "Ops", "members": ["bob"] }))
        .await;
    let room = created
        .header("location")
        .expect("location")
        .trim_start_matches("/chat/")
        .to_owned();
    let list = app.get("/chat").acting_as(&bob).await;
    list.assert_inertia().equals("chat.rooms.0.invited", true);
    let preview = app.get(format!("/chat/{room}")).acting_as(&bob).await;
    preview
        .assert_inertia()
        .equals("chat.room.name", "Ops")
        .equals("chat.room.canSend", false)
        .has_count("chat.room.messages", 0);
}

#[laravel::test(app = support::app)]
async fn encrypted_chats_never_reuse_plain_rooms_or_accept_web_messages(app: Application) {
    let (alice, _, _) = trio(&app).await;
    let make = |encrypted: bool, direct: bool| {
        app.post("/chat/rooms")
            .acting_as(&alice)
            .json(json!({ "name": if direct { "" } else { "Team" }, "members": ["bob"], "direct": direct, "encrypted": encrypted }))
    };
    let plain = make(false, true).await;
    plain.assert_redirect();
    let direct = make(true, true).await;
    direct.assert_redirect();
    assert_ne!(direct.header("location"), plain.header("location"));
    let again = make(true, true).await;
    assert_eq!(again.header("location"), direct.header("location"));
    for response in [direct, make(true, false).await] {
        let room = response
            .header("location")
            .expect("room")
            .trim_start_matches("/chat/")
            .to_owned();
        let data = page(&app, &alice, &room).await;
        assert_eq!(data["room"]["encrypted"], true);
        assert_eq!(data["room"]["canSend"], false);
        app.post(format!("/chat/rooms/{room}/files"))
            .acting_as(&alice)
            .json(json!({ "fileId": 999_999, "role": "viewer" }))
            .await
            .assert_forbidden();
        app.post(format!("/chat/rooms/{room}/messages"))
            .acting_as(&alice)
            .json(json!({ "body": "should not be stored" }))
            .await
            .assert_forbidden();
    }
}
