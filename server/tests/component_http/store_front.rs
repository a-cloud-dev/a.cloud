use laravel::testing::prelude::*;
use serde_json::{Value, json};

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

async fn front(world: &World) -> Value {
    world.page("/store", "store/Store", "view").await
}

async fn status_of(world: &World, path: &str) -> u16 {
    let asked = world.app.get(path).acting_as(&world.admin);
    let answer = asked.header("x-acloud-zone", "admin").await;
    answer.status().as_u16()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_this_server_cannot_run_is_not_offered() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[
        release("chain-tail", "1.0.0", Fixture::Tail),
        release("old", "1.0.0", Fixture::Gallery),
        release("newer", "1.0.0", Fixture::Gallery),
    ]);
    shelf.relist("old", &[("runtime", json!("wasm"))]);
    shelf.relist("newer", &[("scopes", json!(["acloud:platform/teleport"]))]);
    world.subscribe(&shelf).await;

    let view = front(&world).await;
    let listed: Vec<&Value> = view["apps"]
        .as_array()
        .expect("apps")
        .iter()
        .map(|card| &card["id"])
        .collect();

    assert_eq!(listed, ["chain-tail"]);
    assert_eq!(status_of(&world, "/store/apps/old").await, 404);
    assert_eq!(status_of(&world, "/store/apps/chain-tail").await, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_installed_app_gets_no_update_this_server_cannot_run() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[release("chain-tail", "1.0.0", Fixture::Tail)]);
    world.subscribe(&shelf).await;
    world.take_offer("chain-tail").await;
    let old = [("runtime", json!("wasm")), ("version", json!("2.0.0"))];
    shelf.relist("chain-tail", &old);
    world.sync().await;

    let view = front(&world).await;

    let app = card(&view, "chain-tail");
    assert_eq!(app["state"], "installed");
    assert_eq!(app["version"], "1.0.0");
    assert_eq!(view["updates"], 0);
}
