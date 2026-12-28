use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, confirming, release};
use crate::component_http::world::World;

const LATER: &str = "99.0.0";

fn other(version: &'static str, needs_cloud: &'static str) -> Release {
    Release {
        scopes: "",
        needs_cloud,
        ..release("other", version, Fixture::Gallery)
    }
}

async fn card(world: &World) -> Value {
    let app = world.page("/store/apps/other", "store/App", "app").await;
    app["card"].clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_app_for_a_newer_server_names_the_version_and_cannot_be_installed() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[other("1.0.0", LATER)]);
    world.subscribe(&shelf).await;

    let shown = card(&world).await;
    assert_eq!(shown["needsCloud"], LATER, "{shown}");
    assert_eq!(shown["state"], "available");

    shelf.relist("other", &[("minAcloud", Value::Null)]);
    world.sync().await;
    assert_eq!(card(&world).await["needsCloud"], Value::Null);
    let offer = world.offer("other").await;
    let reason = offer["blocked"].as_str().expect("a reason");
    assert!(reason.contains(LATER), "{reason}");
    world.take("other", confirming(&offer)).await;
    assert_eq!(card(&world).await["state"], "available");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_update_for_a_newer_server_is_no_update_and_the_app_runs_on() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[other("1.0.0", "0.7.0")]);
    world.subscribe(&shelf).await;
    world.take_offer("other").await;

    shelf.publish(&[other("2.0.0", LATER)]);
    world.sync().await;

    let shown = card(&world).await;
    assert_eq!(shown["state"], "installed", "{shown}");
    assert_eq!(shown["needsCloud"], LATER);
    let view = world.page("/store", "store/Store", "view").await;
    assert_eq!(view["updates"], json!(0));

    shelf.publish(&[other("2.0.0", "0.7.0")]);
    world.sync().await;
    assert_eq!(card(&world).await["state"], "update");
}
