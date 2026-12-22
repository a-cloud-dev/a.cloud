#![expect(clippy::expect_used)]

use crate::client;
use crate::running;
use client::Request;
use running::{PASSWORD, Running};
use serde_json::{Value, json};

fn page(html: &str) -> Value {
    let marker = "<script data-page=\"app\" type=\"application/json\">";
    let start = html.find(marker).expect("an inertia page") + marker.len();
    let end = html[start..]
        .find("</script>")
        .expect("end of the page data")
        + start;
    let json = html[start..end]
        .replace("\\u0022", "\"")
        .replace("\\u003C", "<")
        .replace("\\u003E", ">")
        .replace("\\u0026", "&");
    serde_json::from_str(&json).expect("page json")
}

async fn signed_in() -> Running {
    let mut server = Running::start_with(&[]).await;
    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(server.send(setup).await.0, 302);
    server.cookies.clear();
    let login = Request::post("/login").json(&json!({"login": "root", "password": PASSWORD}));
    assert_eq!(server.send(login).await.0, 302);
    server
}

#[tokio::test(flavor = "multi_thread")]
async fn the_notification_feed_is_deferred_and_loads_for_the_signed_in_user() {
    let mut server = signed_in().await;
    let (status, html) = server.send(Request::get("/home")).await;
    assert_eq!(status, 200);
    let first = page(&html);
    assert!(
        first["props"].get("notifications").is_none(),
        "the feed is not part of the first response"
    );
    let version = first["version"].as_str().expect("version").to_owned();

    let partial = Request::get("/home")
        .header("x-inertia", "true")
        .header("x-inertia-version", version)
        .header("x-inertia-partial-component", "home/Home")
        .header("x-inertia-partial-data", "notifications");
    let reply = server.send_reply(partial).await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    let feed =
        serde_json::from_str::<Value>(&reply.body).expect("json")["props"]["notifications"].clone();
    assert_eq!(feed["unread"], 0);
    assert_eq!(feed["items"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_full_search_page_carries_the_answer_as_props() {
    let mut server = signed_in().await;
    let (status, html) = server.send(Request::get("/search/results?q=budget")).await;
    assert_eq!(status, 200);
    let loaded = page(&html);
    assert_eq!(loaded["component"], "search/Results");
    assert_eq!(loaded["props"]["query"], "budget");
    assert!(loaded["props"]["answer"]["groups"].is_array());
    assert!(loaded["props"]["answer"]["facets"]["kinds"].is_array());
}

#[tokio::test(flavor = "multi_thread")]
async fn home_defers_mail_and_chat_and_the_suite_carries_unread_badges() {
    let mut server = signed_in().await;
    let (status, html) = server.send(Request::get("/home")).await;
    assert_eq!(status, 200);
    let first = page(&html);
    assert!(first["props"].get("mail").is_none());
    assert!(first["props"].get("chat").is_none());
    assert!(first["props"].get("badges").is_none());
    let version = first["version"].as_str().expect("version").to_owned();

    let partial = Request::get("/home")
        .header("x-inertia", "true")
        .header("x-inertia-version", version)
        .header("x-inertia-partial-component", "home/Home")
        .header("x-inertia-partial-data", "mail,chat,badges,preferences");
    let reply = server.send_reply(partial).await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    let props = serde_json::from_str::<Value>(&reply.body).expect("json")["props"].clone();
    assert_eq!(props["badges"]["chat"], 0);
    assert_eq!(props["badges"]["mail"], 0);
    assert_eq!(props["preferences"]["theme"], "system");
    assert!(props.get("mail").is_some());
    assert!(props.get("chat").is_some());
}
