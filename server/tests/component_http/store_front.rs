use laravel::testing::prelude::*;
use serde_json::Value;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Shelf, release};
use crate::component_http::world::World;

async fn seen(world: &World, id: &str, field: &str, headers: &[(&str, &str)]) -> Value {
    let mut request = world
        .app
        .get("/store")
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin");
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let response = request.await;
    response.assert_ok();
    let view = response
        .assert_inertia()
        .component("store/Store")
        .prop("view")
        .cloned()
        .expect("page props");
    card(&view, id)[field].clone()
}

fn card(view: &Value, id: &str) -> Value {
    view["apps"]
        .as_array()
        .expect("apps")
        .iter()
        .find(|card| card["id"] == id)
        .expect("the app is listed")
        .clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn names_follow_the_language_of_the_person_looking() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[release("chain-tail", "1.0.0", Fixture::Tail)]);
    world.subscribe(&shelf).await;
    let german = [("accept-language", "de-DE,de;q=0.9,en;q=0.8")];
    let chosen = [
        ("accept-language", "en-US,en;q=0.9"),
        ("cookie", "acloud.locale=de"),
    ];
    assert_eq!(
        seen(&world, "chain-tail", "name", &[]).await,
        "App chain-tail"
    );
    assert_eq!(
        seen(&world, "chain-tail", "name", &german).await,
        "Programm chain-tail"
    );
    assert_eq!(
        seen(&world, "chain-tail", "name", &chosen).await,
        "Programm chain-tail"
    );
}
