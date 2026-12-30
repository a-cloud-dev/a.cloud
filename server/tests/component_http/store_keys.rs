use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_core::Cloud;
use acloud_platform::secrets;
use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, confirming, release};
use crate::component_http::world::World;

const PLUGIN: &str = "chain-tail";
const HOST: &str = "api.example.org";
const VALUE: &str = "sk-test-only-4f81";

fn keyed() -> Release {
    let mut release = release(PLUGIN, "1.0.0", Fixture::Tail);
    release.sections =
        "http = [\"api.example.org\"]\n[secrets]\ntoken = \"Token of the other service\"\n";
    release
}

async fn installed() -> World {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[keyed()]);
    world.subscribe(&shelf).await;
    let request = confirming(&world.offer(PLUGIN).await);
    let response = world
        .app
        .post(format!("/store/apps/{PLUGIN}/install"))
        .acting_as(&world.admin)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .json(request)
        .await;
    assert!(response.status().as_u16() < 400, "{}", response.status());
    world
}

async fn put(world: &World, account: &Account, body: Value) -> u16 {
    world
        .app
        .put(format!("/admin/plugins/{PLUGIN}/component-secrets"))
        .acting_as(account)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .json(body)
        .await
        .status()
        .as_u16()
}

async fn shown(world: &World) -> Value {
    let response = world
        .app
        .get(format!("/admin/apps/{PLUGIN}"))
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin")
        .await;
    response.assert_ok();
    let app = response.assert_inertia().prop("app").cloned();
    app.expect("the app of the page")
}

async fn sent_to(world: &World) -> Option<String> {
    let cloud = world.app.resolve::<Cloud>().await;
    let mut c = cloud.db.acquire().await.expect("a connection");
    let hosts = secrets::hosts_of(&mut c, (DEFAULT_COMPONENT_SCOPE, PLUGIN), &["token"])
        .await
        .expect("hosts");
    hosts.get("token").cloned()
}

fn key(name: &str, value: &str, host: &str) -> Value {
    json!({ "name": name, "value": value, "host": host })
}

#[tokio::test]
async fn an_administrator_keeps_and_removes_a_key_that_is_never_sent_back() {
    let world = installed().await;
    let app = shown(&world).await;
    assert_eq!(app["secretHosts"], json!([HOST]));
    assert_eq!(app["secrets"][0]["label"], "Token of the other service");
    assert_eq!(app["secrets"][0]["sentTo"], Value::Null);

    assert!(put(&world, &world.admin, key("token", VALUE, HOST)).await < 400);
    let app = shown(&world).await;
    assert_eq!(app["secrets"][0]["sentTo"], HOST);
    assert!(!app.to_string().contains(VALUE));

    let empty = json!({ "name": "token", "value": null, "host": null });
    assert!(put(&world, &world.admin, empty).await < 400);
    assert_eq!(sent_to(&world).await, None);
}

#[tokio::test]
async fn a_key_is_kept_only_by_an_administrator_for_a_named_secret_and_address() {
    let world = installed().await;
    assert_eq!(
        put(&world, &world.member, key("token", VALUE, HOST)).await,
        403
    );
    for refused in [
        key("other", VALUE, HOST),
        key("token", VALUE, "attacker.example.org"),
        key("token", "two\nlines", HOST),
        key("token", "", HOST),
        json!({ "name": "token", "value": VALUE, "host": null }),
    ] {
        assert_eq!(
            put(&world, &world.admin, refused.clone()).await,
            422,
            "{refused}"
        );
    }
    assert_eq!(sent_to(&world).await, None);
}
