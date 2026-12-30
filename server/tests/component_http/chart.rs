use acloud_core::Cloud;
use acloud_core::agents::{READ, WRITE};
use acloud_core::iam::By;
use acloud_core::users::UserUpdate;
use acloud_rights::zones::{ExposurePolicy, OutsideUi, TargetKind};
use laravel::testing::prelude::*;
use serde_json::json;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::tools::{Served, call};
use crate::component_http::world::World;

const PLUGIN: &str = "chart";
const BY_HAND: &str = "x-plugin-by-hand";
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

async fn close_the_administration(world: &World) {
    let cloud = world.app.resolve::<Cloud>().await;
    let policy = ExposurePolicy {
        target_kind: TargetKind::App,
        target_id: "admin".to_owned(),
        min_zone_id: "vpn".to_owned(),
        outside_ui: OutsideUi::Lock,
        mask_metadata: false,
        allow_cross_zone_write_only: false,
    };
    let policies = &cloud.access;
    policies
        .save_policies(&By::System("test"), &[policy])
        .await
        .expect("a rule");
}

async fn positions_are_shown(world: &World, shown: bool) {
    let page = world.app.get("/admin/users").acting_as(&world.admin).await;
    page.assert_inertia().equals("me.showsPosition", shown);
    let asked = world.app.get("/share-targets?q=component-member");
    let found = asked.acting_as(&world.admin).await.json();
    let expected = if shown { "Cook" } else { "" };
    assert_eq!(found["people"][0]["title"], expected);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn titles_are_shown_only_while_an_app_that_needs_them_is_installed() {
    let world = World::new().await;
    let details = json!({
        "displayName": "Mia", "email": null, "isAdmin": false, "isDisabled": false,
        "quotaBytes": null, "title": "Cook", "department": "Kitchen",
    });
    let address = format!("/admin/users/{}", world.member.user.id);
    let given = world.app.put(address.as_str()).json(details);
    given.acting_as(&world.admin).await.assert_redirect();
    positions_are_shown(&world, false).await;

    let shelf = Shelf::open().await;
    shelf.publish(&[chart()]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    positions_are_shown(&world, true).await;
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

    for said in [
        world.app.get(api("Boss")).header(BY_HAND, "1"),
        world.app.post(api("Boss")).header(BY_HAND, "1"),
        world.app.get(page("Boss")).header(BY_HAND, "1"),
        world.app.post(page("Boss")).json(json!({})),
    ] {
        let said = said.header("x-plugin-call", "1").acting_as(member).await;
        assert!(said.text().contains("denied"), "{}", said.text());
    }
    assert_eq!(title(&world).await, "");

    let pressed = async |title: &str| {
        let request = world.app.post(page(title)).json(json!({}));
        let request = request.header("x-plugin-call", "1").header(BY_HAND, "1");
        request.acting_as(member).await.text()
    };
    let said = pressed("Cook").await;
    assert!(said.contains("promoted"), "{said}");
    assert_eq!(title(&world).await, "Cook");

    close_the_administration(&world).await;
    let said = pressed("Boss").await;
    assert!(said.contains("denied"), "{said}");
    assert_eq!(title(&world).await, "Cook");

    let served = Served::listening(world, String::new()).await;
    let writer = served.client_of(PLUGIN, READ | WRITE, Some(true)).await;
    let input = json!({ "path": format!("{person}/Boss") });
    let (_, text) = call(&writer, "chart_promote", input).await;
    assert!(text.contains("denied"), "{text}");
    assert_eq!(title(&served.world).await, "Cook");
}
