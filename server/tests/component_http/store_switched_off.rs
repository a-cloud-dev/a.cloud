use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, confirming, edges, release, wanted};
use crate::component_http::world::{self, World};

const TAIL: &str = "chain-tail";
const MIDDLE: &str = "chain-middle";
const FRONT: &str = "chain-front";
const OTHER: &str = "chain-other";

async fn stocked(releases: &[Release]) -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(releases);
    world.subscribe(&shelf).await;
    (world, shelf)
}

async fn switch(world: &World, id: &str, is_on: bool) {
    let path = format!("/admin/apps/{id}/enabled");
    let (status, body) = world
        .admin_send("PUT", &path, json!({ "enabled": is_on }))
        .await;
    assert_eq!(status, 302, "{body}");
}

async fn app(world: &World, id: &str) -> Value {
    world
        .page(&format!("/admin/apps/{id}"), "admin/App", "app")
        .await
}

fn chain_releases() -> [Release; 3] {
    [
        release(TAIL, "1.0.0", Fixture::Tail),
        release(MIDDLE, "1.0.0", Fixture::Middle),
        release(FRONT, "1.0.0", Fixture::Front),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn a_switched_off_app_blocks_nothing_and_is_never_called() {
    let [tail, middle, front] = chain_releases();
    let other = release(OTHER, "1.0.0", Fixture::Tail);
    let (world, _shelf) = stocked(&[tail, middle, front, other]).await;
    for id in [TAIL, MIDDLE] {
        world.take_offer(id).await;
    }
    let offer = world.offer(FRONT).await;
    assert_eq!(offer["blocked"], Value::Null, "{offer}");
    world.take_offer(FRONT).await;
    assert_eq!(world.call("lamp").await.0, 200);

    switch(&world, TAIL, false).await;
    let (status, body) = world.call("lamp").await;
    assert_eq!(status, 503, "{body}");

    world.take_offer(OTHER).await;
    assert_eq!(world.call("lamp").await.0, 503);
    let second = world.database.process().await;
    let (status, body) = world::call(&second, &world.member, "lamp").await;
    assert_eq!(status, 503, "{body}");
    let engine = world.engine(&second, "").await;
    assert_eq!(
        engine["runtime"]["serving"],
        engine["runtime"]["active"]["generation"]
    );
    app::testing::stop_component_runtime(&second)
        .await
        .expect("stop the second process");

    switch(&world, TAIL, true).await;
    assert_eq!(world.call("lamp").await.0, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_switched_off_app_is_updated_taken_back_and_removed() {
    let [tail, middle, front] = chain_releases();
    let (world, shelf) = stocked(&[tail, middle, front]).await;
    for id in [TAIL, MIDDLE] {
        world.take_offer(id).await;
    }
    switch(&world, TAIL, false).await;
    let [_, middle, front] = chain_releases();
    shelf.publish(&[release(TAIL, "2.0.0", Fixture::UpgradedTail), middle, front]);
    world.sync().await;
    let offer = world.offer(TAIL).await;
    assert_eq!(offer["turnsOn"], true);
    let mut kept_off = confirming(&offer);
    kept_off["turnOn"] = json!(false);
    let (status, body) = world.take(TAIL, kept_off).await;
    assert_eq!(status, 302, "{body}");
    let found = app(&world, TAIL).await;
    assert_eq!(found["isEnabled"], false);
    assert_eq!(found["versions"][0]["isCurrent"], true);

    let older = &found["versions"][1];
    let back = json!({
        "digest": older["digest"],
        "expectedRevision": found["revision"],
        "permissions": wanted(older),
        "connections": edges(older),
    });
    let (status, body) = world
        .admin_send("POST", &format!("/admin/apps/{TAIL}/version"), back)
        .await;
    assert_eq!(status, 302, "{body}");
    let found = app(&world, TAIL).await;
    assert_eq!(found["isEnabled"], false);
    assert_eq!(found["versions"][1]["isCurrent"], true);

    let remove = format!("/admin/apps/{TAIL}");
    let (status, body) = world.admin_send("DELETE", &remove, json!({})).await;
    assert_eq!(status, 409, "{body}");
    assert!(body.contains(MIDDLE), "{body}");
    switch(&world, MIDDLE, false).await;
    for id in [MIDDLE, TAIL] {
        let remove = format!("/admin/apps/{id}");
        let (status, body) = world.admin_send("DELETE", &remove, json!({})).await;
        assert_eq!(status, 302, "{body}");
    }
    world.take_offer(TAIL).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_administrator_picks_one_of_several_providers() {
    let [tail, middle, front] = chain_releases();
    let other = release(OTHER, "1.0.0", Fixture::Tail);
    let (world, _shelf) = stocked(&[tail, middle, front, other]).await;
    world.take_offer(TAIL).await;
    world.take_offer(OTHER).await;
    let offer = world.offer(MIDDLE).await;
    assert_eq!(offer["blocked"], Value::Null, "{offer}");
    let choice = &offer["choices"][0];
    assert_eq!(choice["required"], true);
    let mut names: Vec<_> = choice["candidates"]
        .as_array()
        .expect("candidates")
        .iter()
        .map(|view| view["edge"]["provider"].as_str().expect("provider"))
        .collect();
    names.sort_unstable();
    assert_eq!(names, [OTHER, TAIL]);

    let before = world.traces().await;
    let none = confirming(&offer);
    let mut stranger = none.clone();
    stranger["choices"] = json!([{ "interface": choice["interface"], "provider": FRONT }]);
    let mut twice = none.clone();
    let picked = json!({ "interface": choice["interface"], "provider": OTHER });
    twice["choices"] = json!([picked, picked]);
    for request in [none.clone(), stranger, twice] {
        let (status, body) = world.take(MIDDLE, request).await;
        assert_eq!(status, 409, "{body}");
    }
    assert_eq!(world.traces().await, before);

    let mut request = none;
    request["choices"] = json!([picked]);
    let (status, body) = world.take(MIDDLE, request).await;
    assert_eq!(status, 302, "{body}");
    let engine = world.engine(&world.app, "").await;
    let approvals = engine["approvals"].as_array().expect("approvals");
    assert_eq!(approvals.len(), 1, "{approvals:?}");
    assert_eq!(approvals[0]["provider"], OTHER);
}
