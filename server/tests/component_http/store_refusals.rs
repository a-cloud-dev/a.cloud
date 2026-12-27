use acloud_apps::Which;
use acloud_core::Cloud;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, confirming, release};
use crate::component_http::world::{FRONT, MIDDLE, TAIL, World};

const CONFIG: &str = r#""acloud:platform/config""#;
const WITH_IDENTITY: &str = r#""acloud:platform/config", "acloud:platform/identity""#;
const IDENTITY: &str = "acloud:platform/identity";
const CHAIN: &str = "front>middle>tail:lamp";

fn chain(version: &'static str, fixture: Fixture) -> [Release; 3] {
    [
        Release {
            scopes: WITH_IDENTITY,
            ..release(TAIL, version, fixture)
        },
        release(MIDDLE, "1.0.0", Fixture::Middle),
        release(FRONT, "1.0.0", Fixture::Front),
    ]
}

async fn installed_chain() -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&chain("1.0.0", Fixture::Tail));
    world.subscribe(&shelf).await;
    for app in [TAIL, MIDDLE, FRONT] {
        world.take_offer(app).await;
    }
    (world, shelf)
}

async fn app(world: &World, id: &str) -> Value {
    let path = format!("/admin/apps/{id}");
    world.page(&path, "admin/App", "app").await
}

async fn publish_update(world: &World, shelf: &Shelf) {
    shelf.publish(&chain("2.0.0", Fixture::UpgradedTail));
    world.sync().await;
}

async fn allow(world: &World, id: &str, refusal: &Value) {
    let path = format!("/admin/apps/{id}/allow");
    let (status, body) = world.admin_send("POST", &path, refusal.clone()).await;
    assert_eq!(status, 302, "{body}");
}

async fn holds(world: &World, plugin: &str, capability: &str) -> bool {
    let cloud = world.app.resolve::<Cloud>().await;
    let generation = acloud_apps::generation(
        &mut cloud.connection().await.expect("generation"),
        "default",
        Which::Active,
    )
    .await
    .expect("generation")
    .expect("active");
    acloud_core::testing::rights::holds(
        &mut cloud.connection().await.expect("capability"),
        "default",
        generation.generation,
        plugin,
        capability,
        None,
    )
    .await
    .expect("capability")
}

fn turned_off(page: &Value, kind: &str) -> Value {
    let list = page["turnedOff"].as_array().expect("turned off");
    assert_eq!(list.len(), 1, "{page}");
    assert_eq!(list[0]["refusal"]["kind"], kind);
    list[0]["refusal"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_revoked_permission_stays_off_through_an_update_until_allowed() {
    let (world, shelf) = installed_chain().await;
    assert!(holds(&world, TAIL, IDENTITY).await);
    decide(&world, false).await;

    publish_update(&world, &shelf).await;
    let offer = world.offer(TAIL).await;
    let shown = offer["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .find(|view| view["permission"]["capability"] == IDENTITY)
        .expect("the permission")
        .clone();
    assert_eq!(shown["isTurnedOff"], true);
    assert_eq!(shown["isNew"], false);
    world.take_offer(TAIL).await;

    assert!(!holds(&world, TAIL, IDENTITY).await);
    let refusal = turned_off(&app(&world, TAIL).await, "permission");
    allow(&world, TAIL, &refusal).await;
    assert!(holds(&world, TAIL, IDENTITY).await);
    assert_eq!(app(&world, TAIL).await["turnedOff"], json!([]));
}

async fn decide(world: &World, is_granted: bool) {
    if is_granted {
        let refusal = json!({"kind": "permission", "subject": IDENTITY, "object": ""});
        return allow(world, TAIL, &refusal).await;
    }
    let choice =
        json!({"plugin": TAIL, "capability": IDENTITY, "resource": null, "granted": false});
    let (status, body) = world
        .admin_send("PUT", "/admin/plugins/components/grants", choice)
        .await;
    assert_eq!(status, 302, "{body}");
}

async fn version_of(world: &World, id: &str) -> Value {
    app(world, id).await["installedVersion"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_shown_before_a_right_was_taken_back_or_allowed_again_is_not_confirmed() {
    let (world, shelf) = installed_chain().await;
    publish_update(&world, &shelf).await;
    let shown = world.offer(TAIL).await;
    for is_granted in [false, true] {
        let shown = if is_granted {
            world.offer(TAIL).await
        } else {
            shown.clone()
        };
        decide(&world, is_granted).await;

        let (status, body) = world.take(TAIL, confirming(&shown)).await;

        assert_eq!(status, 409, "granted {is_granted}: {body}");
        assert_eq!(version_of(&world, TAIL).await, "1.0.0");
    }
    world.take_offer(TAIL).await;
    assert_eq!(version_of(&world, TAIL).await, "2.0.0");
}

async fn revoke_the_tail(world: &World) {
    let engine = world.engine(&world.app, "").await;
    let edge = engine["approvals"]
        .as_array()
        .expect("approvals")
        .iter()
        .find(|edge| edge["consumer"] == MIDDLE)
        .expect("the middle uses the tail");
    let mut body = edge.clone();
    body["approved"] = json!(false);
    let (status, body) = world
        .admin_send("PUT", "/admin/plugins/components/approvals", body)
        .await;
    assert_eq!(status, 302, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_revoked_connection_stays_off_blocks_nothing_and_returns_when_allowed() {
    let (world, shelf) = installed_chain().await;
    assert_eq!(world.call("lamp").await, (200, CHAIN.to_owned()));
    revoke_the_tail(&world).await;
    let (status, body) = world.call("lamp").await;
    assert_eq!(status, 403, "{body}");

    publish_update(&world, &shelf).await;
    let offer = world.offer(TAIL).await;
    assert_eq!(offer["connections"][0]["isTurnedOff"], true, "{offer}");
    assert_eq!(offer["blocked"], Value::Null, "{offer}");
    world.take_offer(TAIL).await;
    let (status, body) = world.call("lamp").await;
    assert_eq!(status, 403, "{body}");

    let refusal = turned_off(&app(&world, MIDDLE).await, "connection");
    allow(&world, MIDDLE, &refusal).await;
    let (status, body) = world.call("lamp").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(app(&world, MIDDLE).await["turnedOff"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_package_the_source_changed_after_it_was_shown_is_not_installed() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[release(TAIL, "1.0.0", Fixture::Tail)]);
    world.subscribe(&shelf).await;
    let shown = world.offer(TAIL).await;
    let before = world.traces().await;
    let changed = Release {
        scopes: WITH_IDENTITY,
        ..release(TAIL, "1.0.0", Fixture::Tail)
    };

    shelf.put(&format!("/{TAIL}-1.0.0.acpkg"), changed.package());
    let (status, body) = world.take(TAIL, confirming(&shown)).await;
    assert_eq!(status, 422, "{body}");
    shelf.publish(&[changed]);
    world.sync().await;
    let (status, body) = world.take(TAIL, confirming(&shown)).await;
    assert_eq!(status, 409, "{body}");

    assert_eq!(world.traces().await, before);
}
