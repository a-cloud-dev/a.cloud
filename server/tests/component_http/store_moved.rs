use serde_json::Value;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store::stocked;
use crate::component_http::store_world::{Shelf, release};
use crate::component_http::world::World;

const OLD: &str = "chain-tail";
const NEW: &str = "chain-middle";

async fn offered(world: &World) -> Vec<String> {
    let view = world.page("/store", "store/Store", "view").await;
    let apps = view["apps"].as_array().expect("apps");
    apps.iter()
        .filter_map(|app| app["id"].as_str())
        .filter(|id| [OLD, NEW].contains(id))
        .map(str::to_owned)
        .collect()
}

async fn source(world: &World) -> Value {
    let store = world.sync().await;
    let all = store["registries"].as_array().expect("registries");
    let ours: Vec<&Value> = all.iter().filter(|one| one["id"] == "fixtures").collect();
    assert_eq!(ours.len(), 1, "{ours:?}");
    ours[0].clone()
}

#[tokio::test]
async fn a_source_that_moved_offers_only_what_its_new_address_lists() {
    let (world, before) = stocked(&[release(OLD, "1.0.0", Fixture::Tail)]).await;
    assert_eq!(offered(&world).await, [OLD]);
    let after = Shelf::open().await;
    after.publish(&[release(NEW, "1.0.0", Fixture::Middle)]);

    world.subscribe(&after).await;

    assert_eq!(offered(&world).await, [NEW]);
    let moved = source(&world).await;
    assert_eq!(moved["url"], format!("{}/index.json", after.url));
    assert_ne!(before.url, after.url);
}

#[tokio::test]
async fn a_source_that_moved_to_a_silent_address_offers_nothing_old() {
    let (world, _before) = stocked(&[release(OLD, "1.0.0", Fixture::Tail)]).await;
    let silent = Shelf::open().await;

    world.subscribe(&silent).await;

    assert!(offered(&world).await.is_empty());
}
