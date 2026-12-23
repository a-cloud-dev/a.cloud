use acloud_core::Cloud;
use acloud_core::mail::{AppendOptions, Role};
use app::support::Account;
use bytes::Bytes;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

const PAGE: &str = r#"{"name":"Inbox","icon":"folder","nav":[]}"#;
const NEWS: &str = concat!(
    "From: News <news@sender.example>\r\nSubject: s\r\nMIME-Version: 1.0\r\n",
    "Content-Type: multipart/related; boundary=b\r\n\r\n",
    "--b\r\nContent-Type: text/html\r\n\r\n",
    "<p>Hello</p><img src=\"cid:logo\" alt=\"L\" width=\"20\" height=\"20\">",
    "<img src=\"https://cdn.sender.example/a.png\" alt=\"A\" width=\"20\" height=\"20\">\r\n",
    "--b\r\nContent-Type: image/png\r\nContent-ID: <logo>\r\nContent-Transfer-Encoding: base64\r\n\r\n",
    "iVBORw0KGgoAAAANSUhEUg==\r\n--b--\r\n",
);

fn app(id: &'static str, scopes: &'static str) -> Release {
    let mut release = release(id, "1.0.0", Fixture::Gallery);
    release.scopes = scopes;
    release.assets.push(("page/page.js", b"export {}".to_vec()));
    release.assets.push(("page/page.json", PAGE.into()));
    release
}

async fn delivered(world: &World, account: &Account) -> i64 {
    let cloud = world.app.resolve::<Cloud>().await;
    let person = account.user.id;
    let inbox = cloud
        .mail
        .mailbox_by_role(person, Role::Inbox)
        .await
        .expect("an inbox");
    let options = AppendOptions::default();
    let stored = cloud
        .mail
        .append(person, inbox.id, Bytes::from(NEWS), options)
        .await;
    stored.expect("stored").message_id
}

async fn get(world: &World, account: &Account, path: String) -> (u16, String) {
    let response = world
        .app
        .get(path)
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .await;
    (response.status().as_u16(), response.text())
}

async fn allow(world: &World, account: &Account, path: &str, site: &str) -> (u16, String) {
    let response = world
        .app
        .post(format!("{path}/pictures"))
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .header("sec-fetch-site", site)
        .header("content-type", "application/json")
        .json(json!({ "forSender": false }))
        .await;
    (response.status().as_u16(), response.text())
}

fn read(body: &str) -> Value {
    serde_json::from_str(body).expect("json")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_is_shown_to_its_owner_and_pictures_only_after_consent() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[
        app("inbox", r#""acloud:platform/mail""#),
        app("plain", r#""acloud:platform/config""#),
    ]);
    world.subscribe(&shelf).await;
    world.take_offer("inbox").await;
    world.take_offer("plain").await;
    let id = delivered(&world, &world.member).await;
    let path = format!("/plugin-mail/inbox/{id}");

    let (status, body) = get(&world, &world.member, path.clone()).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(read(&body)["showsPictures"], false);
    assert_eq!(read(&body)["remotePictures"], 1);
    assert!(!body.contains("cdn.sender.example"), "{body}");

    let held = get(&world, &world.member, format!("{path}/pictures/0")).await;
    assert_eq!(held.0, 403);

    let inline = world
        .app
        .get(format!("{path}/parts/0"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    assert_eq!(inline.status().as_u16(), 200);
    let headers = inline.headers();
    assert_eq!(headers["content-type"], "image/png");
    assert_eq!(headers["cross-origin-resource-policy"], "same-origin");

    let foreign = allow(&world, &world.member, &path, "cross-site").await;
    assert_eq!(foreign.0, 403);
    let (status, body) = allow(&world, &world.member, &path, "same-origin").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(read(&body)["showsPictures"], true);
    assert!(body.contains(&format!("{path}/pictures/0")), "{body}");

    for other in [
        path.clone(),
        format!("{path}/parts/0"),
        format!("{path}/pictures/0"),
    ] {
        assert_eq!(get(&world, &world.admin, other).await.0, 404);
    }
    let without = get(&world, &world.member, format!("/plugin-mail/plain/{id}")).await;
    assert_eq!(without.0, 403, "{}", without.1);
}
