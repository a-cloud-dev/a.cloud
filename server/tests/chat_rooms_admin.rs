use crate::chat;
use crate::support;
use chat::{group, page, say, trio};
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test(app = support::app)]
async fn admins_rename_a_room_and_set_its_topic_and_members_cannot(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let url = format!("/chat/rooms/{room}");
    app.put(&url)
        .acting_as(&bob)
        .json(json!({ "name": "Mine" }))
        .await
        .assert_forbidden();
    app.put(&url)
        .acting_as(&alice)
        .json(json!({ "name": "Platform", "topic": "Weekly sync" }))
        .await
        .assert_redirect();
    let seen = page(&app, &bob, &room).await;
    assert_eq!(seen["room"]["name"], "Platform");
    assert_eq!(seen["room"]["topic"], "Weekly sync");
    assert_eq!(seen["room"]["canManage"], false);
    assert_eq!(page(&app, &alice, &room).await["room"]["canManage"], true);
}

#[laravel::test(app = support::app)]
async fn roles_change_what_a_member_may_do(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let role = format!("/chat/rooms/{room}/members/bob");
    app.put(&role)
        .acting_as(&bob)
        .json(json!({ "role": "admin" }))
        .await
        .assert_forbidden();
    app.put(&role)
        .acting_as(&alice)
        .json(json!({ "role": "wizard" }))
        .await
        .assert_unprocessable();
    app.put(&role)
        .acting_as(&alice)
        .json(json!({ "role": "moderator" }))
        .await
        .assert_redirect();
    let seen = page(&app, &alice, &room).await;
    let bobs = seen["room"]["members"]
        .as_array()
        .expect("members")
        .iter()
        .find(|m| m["username"] == "bob")
        .expect("bob")
        .clone();
    assert_eq!(bobs["role"], "moderator");
    assert_eq!(page(&app, &bob, &room).await["room"]["canManage"], true);
}

#[laravel::test(app = support::app)]
async fn kicked_and_banned_people_lose_the_room(app: Application) {
    let (alice, bob, carol) = trio(&app).await;
    let room = group(&app, &alice, &[&bob, &carol]).await;
    app.delete(format!("/chat/rooms/{room}/members/carol"))
        .acting_as(&bob)
        .await
        .assert_forbidden();
    app.delete(format!("/chat/rooms/{room}/members/carol"))
        .acting_as(&alice)
        .await
        .assert_redirect();
    app.get(format!("/chat/{room}"))
        .acting_as(&carol)
        .await
        .assert_not_found();
    app.post(format!("/chat/rooms/{room}/bans/bob"))
        .acting_as(&alice)
        .await
        .assert_redirect();
    app.get(format!("/chat/{room}"))
        .acting_as(&bob)
        .await
        .assert_not_found();
    app.post(format!("/chat/rooms/{room}/members"))
        .acting_as(&alice)
        .json(json!({ "username": "bob" }))
        .await
        .assert_forbidden();
    app.delete(format!("/chat/rooms/{room}/bans/bob"))
        .acting_as(&alice)
        .await
        .assert_redirect();
    app.post(format!("/chat/rooms/{room}/members"))
        .acting_as(&alice)
        .json(json!({ "username": "bob" }))
        .await
        .assert_redirect();
}

#[laravel::test(app = support::app)]
async fn notification_modes_silence_a_room_per_person(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let mode = format!("/chat/rooms/{room}/notifications");
    app.put(&mode)
        .acting_as(&bob)
        .json(json!({ "mode": "mute" }))
        .await
        .assert_redirect();
    assert_eq!(
        page(&app, &bob, &room).await["room"]["notifications"],
        "mute"
    );
    say(&app, &alice, &room, json!({ "body": "quiet please" })).await;
    let list = app.get("/chat").acting_as(&bob).await;
    list.assert_inertia().has_count("chat.notifications", 0);
    app.put(&mode)
        .acting_as(&bob)
        .json(json!({ "mode": "all" }))
        .await
        .assert_redirect();
    assert_eq!(
        page(&app, &bob, &room).await["room"]["notifications"],
        "all"
    );
    say(&app, &alice, &room, json!({ "body": "now loud" })).await;
    app.get("/chat")
        .acting_as(&bob)
        .await
        .assert_inertia()
        .has_count("chat.notifications", 1);
    assert_eq!(
        page(&app, &alice, &room).await["room"]["notifications"],
        "all"
    );
}

#[laravel::test(app = support::app)]
async fn older_history_is_reached_by_widening_the_window_or_jumping(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let first = say(&app, &alice, &room, json!({ "body": "message 0" })).await;
    for n in 1..100 {
        say(
            &app,
            &alice,
            &room,
            json!({ "body": format!("message {n}") }),
        )
        .await;
    }
    let latest = page(&app, &bob, &room).await;
    assert_eq!(latest["room"]["hasMore"], true);
    assert_eq!(latest["room"]["window"], 80);
    let shown = |chat: &serde_json::Value| {
        chat["room"]["messages"]
            .as_array()
            .expect("m")
            .iter()
            .filter(|m| m["kind"] == "text")
            .count()
    };
    assert!(shown(&latest) < 100);
    let wide = app
        .get(format!("/chat/{room}?window=300"))
        .acting_as(&bob)
        .await;
    wide.assert_inertia()
        .equals("chat.room.hasMore", false)
        .equals("chat.room.messages.0.kind", "state");
    let around = app
        .get(format!("/chat/{room}?around={first}"))
        .acting_as(&bob)
        .await;
    let props = around.assert_inertia().prop("chat").cloned().expect("chat");
    assert_eq!(shown(&props), 100);
    app.get(format!("/chat/{room}?since=0"))
        .acting_as(&bob)
        .await
        .assert_ok();
}

#[laravel::test(app = support::app)]
async fn unknown_notification_modes_are_refused(app: Application) {
    let (alice, bob, _) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    app.put(format!("/chat/rooms/{room}/notifications"))
        .acting_as(&bob)
        .json(json!({ "mode": "loud" }))
        .await
        .assert_unprocessable();
}

#[laravel::test(app = support::app)]
async fn outsiders_cannot_widen_or_jump_in_the_history(app: Application) {
    let (alice, bob, carol) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let first = say(&app, &alice, &room, json!({ "body": "hello" })).await;
    for query in [
        "window=300".to_owned(),
        format!("around={first}"),
        "since=0".to_owned(),
    ] {
        app.get(format!("/chat/{room}?{query}"))
            .acting_as(&carol)
            .await
            .assert_not_found();
    }
}

#[laravel::test(app = support::app)]
async fn room_search_finds_messages_for_members_only(app: Application) {
    let (alice, bob, carol) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    say(
        &app,
        &alice,
        &room,
        json!({ "body": "Budget review on Friday" }),
    )
    .await;
    say(&app, &alice, &room, json!({ "body": "lunch?" })).await;
    let found = app
        .get(format!("/chat/{room}?q=budget"))
        .acting_as(&bob)
        .await;
    found
        .assert_inertia()
        .has_count("chat.room.hits", 1)
        .equals("chat.room.hits.0.body", "Budget review on Friday")
        .equals("chat.room.hits.0.senderName", "alice");
    let none = app
        .get(format!("/chat/{room}?q=100%25"))
        .acting_as(&bob)
        .await;
    none.assert_inertia().has_count("chat.room.hits", 0);
    app.get(format!("/chat/{room}?q=budget"))
        .acting_as(&carol)
        .await
        .assert_not_found();
}

#[laravel::test(app = support::app)]
async fn a_platform_search_hit_opens_its_message_in_the_room(app: Application) {
    let (alice, bob, carol) = trio(&app).await;
    let room = group(&app, &alice, &[&bob]).await;
    let id = say(&app, &alice, &room, json!({ "body": "the needle" })).await;
    let matrix = app.resolve::<acloud_matrix::Matrix>().await;
    let event = matrix
        .cloud
        .chat
        .event(&room, alice.user.id, &id)
        .await
        .expect("event");
    let hit = format!("/chat/hit/{}", event.stream_pos);
    let opened = app.get(&hit).acting_as(&bob).await;
    opened.assert_redirect_contains("around=");
    assert!(
        opened
            .header("location")
            .expect("location")
            .starts_with("/chat/")
    );
    app.get(&hit).acting_as(&carol).await.assert_not_found();
}
