#![expect(clippy::expect_used)]

use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

pub async fn group(app: &Application, owner: &Account, members: &[&Account]) -> String {
    let names: Vec<String> = members
        .iter()
        .map(|member| member.user.username.clone())
        .collect();
    let created = app
        .post("/chat/rooms")
        .acting_as(owner)
        .json(json!({ "name": "Team", "topic": "Plans", "members": names, "direct": false }))
        .await;
    created.assert_redirect();
    let room = created
        .header("location")
        .expect("location")
        .trim_start_matches("/chat/")
        .to_owned();
    for member in members {
        app.post(format!("/chat/rooms/{room}/join"))
            .acting_as(*member)
            .await
            .assert_redirect();
    }
    room
}

pub async fn say(app: &Application, who: &Account, room: &str, body: Value) -> String {
    app.post(format!("/chat/rooms/{room}/messages"))
        .acting_as(who)
        .json(body)
        .await
        .assert_redirect();
    last_id(app, who, room).await
}

pub async fn page(app: &Application, who: &Account, room: &str) -> Value {
    let response = app.get(format!("/chat/{room}")).acting_as(who).await;
    response.assert_ok();
    response
        .assert_inertia()
        .prop("chat")
        .cloned()
        .expect("chat props")
}

pub async fn last_id(app: &Application, who: &Account, room: &str) -> String {
    let chat = page(app, who, room).await;
    let messages = chat["room"]["messages"].as_array().expect("messages");
    messages
        .iter()
        .rev()
        .find(|message| message["kind"] != "state")
        .expect("a message")["id"]
        .as_str()
        .expect("id")
        .to_owned()
}

pub async fn trio(app: &Application) -> (Account, Account, Account) {
    crate::support::member(app, "root", true).await;
    (
        crate::support::member(app, "alice", false).await,
        crate::support::member(app, "bob", false).await,
        crate::support::member(app, "carol", false).await,
    )
}
