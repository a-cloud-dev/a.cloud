use std::path::PathBuf;

use acloud_core::Cloud;
use acloud_plugins::build_acpkg;
use acloud_plugins::sdk::pack_plugin_dir;
use serde_json::{Value, json};

use crate::component_http::store_world::{Shelf, confirming};
use crate::component_http::world::World;

const WASM: &str = "forms";
const HTTP: &str = "relay";
const RELAY: &str = r#"id = "relay"
name = "Relay"
version = "1.0.0"
runtime = "http"
http_endpoint = "http://127.0.0.1:1"
[capabilities]
scopes = ["files:read"]
http = ["example.test"]
"#;

async fn stocked() -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lighthouse/forms");
    let forms = pack_plugin_dir(&folder, None).expect("pack forms").bytes;
    let relay = build_acpkg(RELAY, None, &[]).expect("pack relay");
    let icon = std::fs::read(folder.join("assets/icon.svg")).expect("icon");
    shelf.put("/forms/1.0.0/assets/icon.svg", icon);
    shelf.publish_packages(&[
        ("forms-1.0.0.acpkg".to_owned(), forms),
        ("relay-1.0.0.acpkg".to_owned(), relay),
    ]);
    world.subscribe(&shelf).await;
    (world, shelf)
}

async fn installed(world: &World) -> Vec<(String, bool)> {
    let cloud = world.app.resolve::<Cloud>().await;
    let records = cloud.plugins.list_plugins().await.expect("plugins");
    records
        .into_iter()
        .filter(|record| record.id == WASM || record.id == HTTP)
        .map(|record| (record.id, record.enabled))
        .collect()
}

#[tokio::test]
async fn older_wasm_and_http_apps_install_in_one_step() {
    let (world, _shelf) = stocked().await;
    let offer = world.offer(HTTP).await;
    let mut fewer = confirming(&offer);
    fewer["permissions"].as_array_mut().expect("list").pop();
    let (status, body) = world.take(HTTP, fewer).await;
    assert_eq!(status, 409, "{body}");
    assert!(installed(&world).await.is_empty());

    let wanted = json!({"capability": "http", "resource": "example.test"});
    assert!(
        offer["permissions"]
            .as_array()
            .expect("list")
            .iter()
            .any(|view| view["permission"] == wanted),
        "{offer}"
    );
    world.take_offer(HTTP).await;
    world.take_offer(WASM).await;

    let mut found = installed(&world).await;
    found.sort();
    assert_eq!(found, [(WASM.to_owned(), true), (HTTP.to_owned(), true)]);
    let cloud = world.app.resolve::<Cloud>().await;
    let granted = cloud.plugins.list_grants(WASM).await.expect("grants");
    let mut scopes: Vec<_> = granted.into_iter().map(|grant| grant.scope).collect();
    scopes.sort();
    assert_eq!(scopes, ["ai:tools", "storage:collections"]);
    let view = world
        .page("/store?section=installed", "store/Store", "view")
        .await;
    for id in [WASM, HTTP] {
        let card = view["apps"]
            .as_array()
            .expect("apps")
            .iter()
            .find(|app| app["id"] == id)
            .unwrap_or(&Value::Null);
        assert_eq!(card["state"], "installed", "{view}");
    }
}
