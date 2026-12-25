use acloud_core::Cloud;
use acloud_core::testing::holds::audit_details;
use acloud_core::testing::plugin_store::put_key;
use serde_json::json;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

const PLUGIN: &str = "chain-tail";
const KEY: &str = "test-only-signing-key-of-32-bytes-or-more";
const SIGNING: &str = "[signing.ticket_key]\nwhy = { en = \"Signs the tickets of calls\" }\n";

fn version(version: &'static str, sections: &'static str) -> Release {
    let mut release = release(PLUGIN, version, Fixture::Tail);
    release.scopes = r#""acloud:platform/config", "acloud:platform/secrets""#;
    release.sections = sections;
    release
}

async fn keep(world: &World, name: &str, value: &str) -> (u16, String) {
    let address = format!("/admin/plugins/{PLUGIN}/component-secrets");
    let body = json!({ "name": name, "value": value, "host": "" });
    world.admin_send("PUT", &address, body).await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_update_that_adds_a_signing_key_asks_again_and_the_key_is_typed_once() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[version("1.0.0", "")]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    shelf.publish(&[version("2.0.0", SIGNING)]);
    world.sync().await;

    let offer = world.offer(PLUGIN).await;

    assert_eq!(offer["isAskingForMore"], true, "{offer}");
    let asked = &offer["permissions"][0];
    assert_eq!(asked["permission"]["capability"], "signing", "{offer}");
    assert_eq!(asked["permission"]["resource"], "ticket_key");
    let hint = asked["hint"].as_str().unwrap_or_default();
    assert!(hint.contains("others accept as coming from you"), "{hint}");
    assert!(
        hint.ends_with("The app says: Signs the tickets of calls"),
        "{hint}"
    );
    assert_eq!(asked["isNew"], true);

    world.take_offer(PLUGIN).await;
    assert_eq!(keep(&world, "ticket_key", "too-short").await.0, 422);
    assert_eq!(keep(&world, "other", KEY).await.0, 422);
    let (status, body) = keep(&world, "ticket_key", KEY).await;
    assert_eq!(status, 302, "{body}");
    let page = format!("/admin/apps/{PLUGIN}");
    let app = world.page(&page, "admin/App", "app").await;

    let secret = &app["secrets"][0];
    assert_eq!(secret["isSigning"], true, "{app}");
    assert_eq!(secret["sentTo"], "");
    assert_eq!(secret["label"], "Signs the tickets of calls");
    assert!(!app.to_string().contains(KEY));
}

const OWN: &str =
    "[signing.letters]\nkind = \"rsa-sha256\"\nwhy = { en = \"Signs your letters\" }\n";

#[tokio::test(flavor = "multi_thread")]
async fn a_key_the_server_makes_is_not_asked_of_the_administrator() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[version("1.0.0", OWN)]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;

    let (status, _) = keep(&world, "letters", KEY).await;
    let page = format!("/admin/apps/{PLUGIN}");
    let app = world.page(&page, "admin/App", "app").await;

    assert_eq!(status, 422);
    assert_eq!(app["secrets"], json!([]), "{app}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_typed_key_that_becomes_a_made_one_is_a_new_right() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[version("1.0.0", SIGNING)]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    shelf.publish(&[version("2.0.0", MADE_FROM_TYPED)]);
    world.sync().await;

    let offer = world.offer(PLUGIN).await;

    assert_eq!(offer["isAskingForMore"], true, "{offer}");
    let asked = &offer["permissions"][0];
    assert_eq!(asked["permission"]["capability"], "own-signing", "{offer}");
    assert_eq!(asked["isNew"], true);
    let hint = asked["hint"].as_str().unwrap_or_default();
    assert!(hint.contains("nobody can read it"), "{hint}");
}

const MADE_FROM_TYPED: &str =
    "[signing.ticket_key]\nkind = \"rsa-sha256\"\nwhy = { en = \"Signs tickets\" }\n";

#[tokio::test(flavor = "multi_thread")]
async fn an_administrator_sees_a_made_key_and_deletes_it() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[version("1.0.0", OWN)]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    let cloud = world.app.resolve::<Cloud>().await;
    put_key(&cloud.db, PLUGIN, "letters").await.unwrap();
    let page = format!("/admin/apps/{PLUGIN}");

    let before = world.page(&page, "admin/App", "app").await;
    let address = format!("/admin/plugins/{PLUGIN}/component-keys");
    let body = json!({ "tenant": "default", "name": "letters" });
    let (status, said) = world.admin_send("DELETE", &address, body.clone()).await;
    let after = world.page(&page, "admin/App", "app").await;

    let key = &before["keys"][0];
    assert_eq!(key["label"], "Signs your letters", "{before}");
    assert_eq!(key["public"], "PUBLICHALF");
    assert_eq!(key["createdAt"], 1_700_000_000);
    assert_eq!(status, 302, "{said}");
    assert_eq!(after["keys"], json!([]));
    assert_eq!(world.admin_send("DELETE", &address, body).await.0, 404);
    let lines = audit_details(&cloud.db, "component.key_delete").await;
    assert_eq!(lines.unwrap().len(), 1);
}
