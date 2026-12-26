use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_rights::zones::{ExposurePolicy, OutsideUi, TargetKind};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, confirming, release};
use crate::component_http::world::World;

const TAIL: &str = "chain-tail";
const MIDDLE: &str = "chain-middle";

async fn stocked(releases: &[Release]) -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(releases);
    world.subscribe(&shelf).await;
    (world, shelf)
}

fn packaged() -> (String, Vec<u8>) {
    let tail = release(TAIL, "1.0.0", Fixture::Tail);
    (format!("{TAIL}-1.0.0.acpkg"), tail.package())
}

async fn assert_not_fetched(world: &World) {
    let offer = world.offer(TAIL).await;
    let reason = offer["blocked"].as_str().unwrap_or_default();
    assert!(reason.contains("outside the registry"), "{offer}");
}

async fn restrict_administration(world: &World) {
    let cloud = world.app.resolve::<Cloud>().await;
    let snapshot = cloud.access.snapshot().await.expect("snapshot");
    let mut policies: Vec<_> = snapshot.policies.values().cloned().collect();
    policies.push(ExposurePolicy {
        target_kind: TargetKind::App,
        target_id: "admin".to_owned(),
        min_zone_id: "admin".to_owned(),
        outside_ui: OutsideUi::Lock,
        mask_metadata: true,
        allow_cross_zone_write_only: false,
    });
    cloud
        .access
        .save_policies(&By::System("test"), &policies)
        .await
        .expect("policies");
}

#[tokio::test]
async fn the_store_is_behind_the_network_zone_of_administration() {
    let (world, _shelf) = stocked(&[release(TAIL, "1.0.0", Fixture::Tail)]).await;
    let request = confirming(&world.offer(TAIL).await);
    let before = world.traces().await;
    restrict_administration(&world).await;
    let page = world
        .app
        .get("/store")
        .acting_as(&world.admin)
        .header("x-acloud-zone", "public")
        .await;
    assert_eq!(page.status(), 403);
    let install = world
        .app
        .post(format!("/store/apps/{TAIL}/install"))
        .acting_as(&world.admin)
        .header("x-acloud-zone", "public")
        .header("accept", "application/json")
        .json(request)
        .await;
    assert_eq!(install.status(), 403);
    assert_eq!(world.traces().await, before);
}

#[tokio::test]
async fn a_package_is_not_fetched_from_another_private_address() {
    let (world, shelf) = stocked(&[release(TAIL, "1.0.0", Fixture::Tail)]).await;
    let other = Shelf::open().await;
    let (name, bytes) = packaged();
    other.put(&format!("/{name}"), bytes.clone());
    shelf.publish_packages_at(&other.url, &[(name, bytes)]);
    world.sync().await;
    assert_not_fetched(&world).await;
}

#[tokio::test]
async fn a_redirect_does_not_leave_the_registry_for_a_private_address() {
    let (world, shelf) = stocked(&[release(TAIL, "1.0.0", Fixture::Tail)]).await;
    let other = Shelf::open().await;
    let (name, bytes) = packaged();
    other.put(&format!("/{name}"), bytes);
    shelf.redirect(&format!("/{name}"), &format!("{}/{name}", other.url));
    assert_not_fetched(&world).await;
}

async fn endless() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut request = [0; 4096];
                let _ = socket.read(&mut request).await;
                let head = b"HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n";
                let mut is_open = socket.write_all(head).await.is_ok();
                while is_open {
                    is_open = socket.write_all(&[b' '; 65_536]).await.is_ok();
                }
            });
        }
    });
    format!("http://{address}/index.json")
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_without_end_is_cut_off_at_the_size_limit() {
    let world = World::new().await;
    let entry = json!({
        "name": "Endless",
        "url": endless().await,
        "publicKeyEd25519": "a".repeat(64),
    });
    let (status, body) = world
        .admin_send("POST", "/admin/store/registries", entry)
        .await;
    assert_eq!(status, 302, "{body}");
    let store = world.page("/admin/store", "admin/Store", "store").await;
    let why = store["registries"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|registry| registry["name"] == "Endless")
        .and_then(|registry| registry["syncError"].as_str())
        .unwrap_or_default();
    assert!(why.contains("larger than"), "{store}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_change_confirms_connections_as_well() {
    let (world, _shelf) = stocked(&[
        release(TAIL, "1.0.0", Fixture::Tail),
        release(MIDDLE, "1.0.0", Fixture::Middle),
    ])
    .await;
    world.take_offer(TAIL).await;
    world.take_offer(MIDDLE).await;
    let path = format!("/admin/apps/{MIDDLE}");
    let found = world.page(&path, "admin/App", "app").await;
    let current = &found["versions"][0];
    let permissions: Vec<Value> = current["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .map(|view| view["permission"].clone())
        .collect();
    let unconfirmed = json!({
        "digest": current["digest"],
        "expectedRevision": found["revision"],
        "permissions": permissions,
        "connections": [],
    });
    let change = format!("{path}/version");
    let (status, body) = world.admin_send("POST", &change, unconfirmed.clone()).await;
    assert_eq!(status, 409, "{body}");
    let mut confirmed = unconfirmed;
    confirmed["connections"] = current["connections"]
        .as_array()
        .expect("connections")
        .iter()
        .map(|view| view["edge"].clone())
        .collect();
    let (status, body) = world.admin_send("POST", &change, confirmed).await;
    assert_eq!(status, 302, "{body}");
}

#[tokio::test]
async fn the_admin_page_shows_what_the_installed_version_may_do() {
    let (world, shelf) = stocked(&[release(TAIL, "1.0.0", Fixture::Tail)]).await;
    world.take_offer(TAIL).await;
    shelf.publish(&[Release {
        scopes: r#""acloud:platform/config", "acloud:platform/identity""#,
        ..release(TAIL, "2.0.0", Fixture::UpgradedTail)
    }]);
    world.sync().await;
    let found = world
        .page(&format!("/admin/apps/{TAIL}"), "admin/App", "app")
        .await;
    let shown: Vec<&Value> = found["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .map(|view| &view["permission"]["capability"])
        .collect();
    assert_eq!(shown, ["acloud:platform/config"]);
}
