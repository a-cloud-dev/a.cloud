use acloud_core::Cloud;
use acloud_core::agents::{READ, WRITE};
use acloud_core::iam::By;
use acloud_core::users::UserUpdate;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::tools::{Served, call};
use crate::component_http::world::World;

const PLUGIN: &str = "chart";
const PAGE: &str = r#"{"name":"Chart","icon":"folder","nav":[]}"#;
const SECTIONS: &str = "[[tools]]\nname = \"promote\"\nabout = { en = \"Gives a title.\" }\n\
    access = \"write\"\ninput = \"tools/path.json\"\n";
const INPUT: &str = r#"{"type": "object", "properties": {"path": {"type": "string"}}}"#;

fn chart() -> Release {
    let mut release = release(PLUGIN, "1.0.0", Fixture::Chart);
    release.scopes = r#""acloud:platform/profiles", "acloud:platform/assistant-tools""#;
    release.sections = SECTIONS;
    release.assets.push(("page/page.js", b"export {}".to_vec()));
    release.assets.push(("page/page.json", PAGE.into()));
    release.assets.push(("tools/path.json", INPUT.into()));
    release
}

async fn administer(world: &World) {
    let cloud = world.app.resolve::<Cloud>().await;
    let member = &world.member.user;
    let change = UserUpdate {
        display_name: member.display_name.clone(),
        email: member.email.clone(),
        is_admin: true,
        is_disabled: false,
        quota_bytes: None,
    };
    let users = &cloud.users;
    users
        .update(&By::System("test"), member.id, &change)
        .await
        .expect("an administrator");
}

async fn title(world: &World) -> String {
    let cloud = world.app.resolve::<Cloud>().await;
    let found = cloud.users.find(world.member.user.id).await;
    found.expect("person").title
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_app_gives_a_title_only_when_an_administrator_presses_in_it() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[chart()]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    let person = world.member.user.id;
    let api = |title: &str| format!("/plugins/{PLUGIN}/api/{person}/{title}");
    let page = |title: &str| format!("/apps/{PLUGIN}/{person}/{title}");
    let member = &world.member;

    let said = world.app.post(api("Boss")).acting_as(member).await;
    assert_eq!(said.text(), "denied");
    administer(&world).await;

    let said = world.app.get(api("Boss")).acting_as(member).await;
    assert_eq!(said.text(), "denied");
    let said = world
        .app
        .get(page("Boss"))
        .header("x-plugin-call", "1")
        .acting_as(member)
        .await;
    assert!(said.text().contains("denied"), "{}", said.text());
    assert_eq!(title(&world).await, "");

    let said = world.app.post(api("Cook")).acting_as(member).await;
    assert_eq!(said.text(), "promoted");
    assert_eq!(title(&world).await, "Cook");
    let said = world
        .app
        .post(page("Head-cook"))
        .header("x-plugin-call", "1")
        .acting_as(member)
        .json(json!({}))
        .await;
    assert!(said.text().contains("promoted"), "{}", said.text());
    assert_eq!(title(&world).await, "Head-cook");

    let served = Served::listening(world, String::new()).await;
    let writer = served.client_of(PLUGIN, READ | WRITE, Some(true)).await;
    let input = json!({ "path": format!("{person}/Boss") });
    let (_, text) = call(&writer, "chart_promote", input).await;
    assert!(text.contains("denied"), "{text}");
    assert_eq!(title(&served.world).await, "Head-cook");
}
