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

#[tokio::test(flavor = "multi_thread")]
async fn built_in_apps_are_installed_and_never_offered() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[release("wiki", "9.0.0", Fixture::Tail)]);
    world.subscribe(&shelf).await;
    let view = world
        .page("/store?section=installed", "store/Store", "view")
        .await;
    for id in ["wiki", "projects"] {
        let found = card(&view, id);
        assert_eq!(found["state"], "installed", "{found}");
        assert_eq!(found["isBuiltin"], true);
        assert_eq!(found["openUrl"], format!("/{id}"));
    }
    let german = [("accept-language", "de-DE")];
    let summary = seen(&world, "wiki", "summary", &german).await;
    assert_eq!(
        summary,
        "Schreibt euer Team-Handbuch in gemeinsamen Bereichen."
    );
    assert_eq!(view["updates"], 0);
    assert_eq!(world.offer("wiki").await, Value::Null);

    let (status, body) = world
        .admin_send(
            "PUT",
            "/admin/apps/wiki/enabled",
            json!({ "enabled": false }),
        )
        .await;
    assert_eq!(status, 302, "{body}");
    let found = world.page("/admin/apps/wiki", "admin/App", "app").await;
    assert_eq!(found["isEnabled"], false);
    assert_eq!(found["card"]["openUrl"], Value::Null);
}
