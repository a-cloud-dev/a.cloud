use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::installations::State;
use acloud_core::testing::aging;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Shelf, confirming, release};
use crate::component_http::world::World;
use crate::support;
use app::support::Account;

const TAIL: &str = "chain-tail";
const INSTALL: &str = "/store/apps/chain-tail/install";
const PACKAGE: &str = "/chain-tail-1.0.0.acpkg";

async fn stocked() -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[release(TAIL, "1.0.0", Fixture::Tail)]);
    world.subscribe(&shelf).await;
    (world, shelf)
}

async fn held(world: &World, shelf: &Shelf) -> Value {
    let offer = world.offer(TAIL).await;
    shelf.hold_packages(true);
    confirming(&offer)
}

async fn post(
    app: &Application,
    who: &Account,
    body: Value,
    headers: &[(&str, &str)],
) -> (u16, String) {
    let mut request = app
        .post(INSTALL)
        .acting_as(who)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json");
    for (name, value) in headers {
        request = request.header(name, *value);
    }
    let response = request.json(body).await;
    (response.status().as_u16(), response.text())
}

async fn seen(world: &World, who: &Account) -> Value {
    seen_on(&world.app, who).await
}

async fn seen_on(server: &Application, who: &Account) -> Value {
    let response = server
        .get("/store")
        .acting_as(who)
        .header("x-acloud-zone", "admin")
        .await;
    response.assert_ok();
    response
        .assert_inertia()
        .component("store/Store")
        .prop("installations")
        .cloned()
        .expect("installations")
}

async fn state_of_tail(world: &World) -> Value {
    let view = world.page("/store", "store/Store", "view").await;
    view["apps"]
        .as_array()
        .and_then(|apps| apps.iter().find(|app| app["id"] == TAIL))
        .map_or(Value::Null, |app| app["state"].clone())
}

async fn eventually<F: AsyncFnMut() -> bool>(mut is_so: F) {
    tokio::time::timeout(Duration::from_secs(60), async {
        while !is_so().await {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("it never happened");
}

async fn begun(world: &World) {
    eventually(async || seen(world, &world.admin).await[0]["state"] == "preparing").await;
}

async fn demote(world: &World, who: &Account) {
    let cloud = world.app.resolve::<Cloud>().await;
    let update = acloud_core::users::UserUpdate {
        display_name: who.user.display_name.clone(),
        email: who.user.email.clone(),
        is_admin: false,
        is_disabled: false,
        quota_bytes: None,
    };
    cloud
        .users
        .update(&acloud_core::iam::By::System("test"), who.user.id, &update)
        .await
        .expect("demote");
}

#[tokio::test]
async fn an_installation_goes_on_when_the_client_goes_away() {
    let (world, shelf) = stocked().await;
    let body = held(&world, &shelf).await;

    tokio::select! {
        answer = post(&world.app, &world.admin, body, &[]) => panic!("{answer:?}"),
        () = begun(&world) => {}
    }
    shelf.hold_packages(false);

    eventually(async || state_of_tail(&world).await == "installed").await;
}

#[tokio::test]
async fn the_same_installation_asked_for_again_joins_the_running_one() {
    let (world, shelf) = stocked().await;
    let body = held(&world, &shelf).await;
    let before = shelf.downloads();

    let (first, second, ()) = tokio::join!(
        post(&world.app, &world.admin, body.clone(), &[]),
        post(&world.app, &world.admin, body, &[]),
        async {
            begun(&world).await;
            shelf.hold_packages(false);
        }
    );

    assert_eq!((first.0, second.0), (302, 302), "{first:?} {second:?}");
    assert_eq!(shelf.downloads() - before, 1);
}

#[tokio::test]
async fn a_caller_that_does_not_wait_is_told_and_can_wait_later() {
    let (world, shelf) = stocked().await;
    let body = held(&world, &shelf).await;

    let (status, answer) = post(
        &world.app,
        &world.admin,
        body.clone(),
        &[("prefer", "wait=0")],
    )
    .await;
    assert_eq!(status, 503, "{answer}");
    let answer: Value = serde_json::from_str(&answer).expect("json");
    assert_eq!(answer["preparing"], true);

    shelf.hold_packages(false);
    let (status, answer) = post(&world.app, &world.admin, body, &[]).await;
    assert_eq!(status, 302, "{answer}");
}

#[tokio::test]
async fn the_store_says_that_an_app_is_prepared_and_once_that_it_is_installed() {
    let (world, shelf) = stocked().await;
    let body = held(&world, &shelf).await;
    let other = support::member(&world.app, "component-other", true).await;

    let (status, answer) = post(&world.app, &world.admin, body, &[("x-inertia", "true")]).await;
    assert!(matches!(status, 302 | 303), "{status} {answer}");
    let preparing = json!([{ "id": TAIL, "name": format!("App {TAIL}"), "state": "preparing", "reason": null, "needs": [] }]);
    assert_eq!(seen(&world, &world.admin).await, preparing);
    assert_eq!(seen(&world, &other).await, preparing);
    assert_eq!(world.offer(TAIL).await, Value::Null);

    shelf.hold_packages(false);
    eventually(async || state_of_tail(&world).await == "installed").await;
    eventually(async || seen(&world, &other).await == json!([])).await;
}

#[tokio::test]
async fn a_refusal_waits_for_the_admin_who_asked_until_it_was_shown() {
    let (world, shelf) = stocked().await;
    let body = held(&world, &shelf).await;
    let other = support::member(&world.app, "component-other", true).await;

    post(&world.app, &world.admin, body, &[("x-inertia", "true")]).await;
    shelf.put(PACKAGE, b"not the package".to_vec());
    shelf.hold_packages(false);
    eventually(async || seen(&world, &other).await == json!([])).await;

    let shown = seen(&world, &world.admin).await;
    assert_eq!(shown[0]["state"], "refused", "{shown}");
    assert!(shown[0]["reason"].is_string(), "{shown}");
    assert_eq!(seen(&world, &world.admin).await, json!([]));
}

#[tokio::test]
async fn an_admin_who_loses_the_right_meanwhile_installs_nothing() {
    let (world, shelf) = stocked().await;
    let body = held(&world, &shelf).await;
    let other = support::member(&world.app, "component-other", true).await;
    let revision = world.revision().await;

    let (answer, ()) = tokio::join!(post(&world.app, &other, body, &[]), async {
        begun(&world).await;
        demote(&world, &other).await;
        shelf.hold_packages(false);
    });

    assert_eq!(answer.0, 403, "{answer:?}");
    assert_eq!(world.revision().await, revision);
}

#[tokio::test]
async fn two_servers_asked_for_the_same_installation_do_it_once() {
    let (world, shelf) = stocked().await;
    let second = world.database.process().await;
    let body = held(&world, &shelf).await;
    let revision = world.revision().await;
    let before = shelf.downloads();

    let at_once = [("prefer", "wait=0")];
    let joined = tokio::join!(
        post(&world.app, &world.admin, body.clone(), &at_once),
        post(&second, &world.admin, body.clone(), &at_once),
    );
    assert_eq!((joined.0.0, joined.1.0), (503, 503), "{joined:?}");
    shelf.hold_packages(false);
    let (first, other) = tokio::join!(
        post(&world.app, &world.admin, body.clone(), &[]),
        post(&second, &world.admin, body, &[]),
    );

    assert_eq!((first.0, other.0), (302, 302), "{first:?} {other:?}");
    assert_eq!(shelf.downloads() - before, 1);
    assert_eq!(world.revision().await, revision + 1);
}

#[tokio::test]
async fn another_server_shows_the_installation_and_how_it_ended() {
    let (world, shelf) = stocked().await;
    let second = world.database.process().await;
    let body = held(&world, &shelf).await;

    post(&world.app, &world.admin, body, &[("x-inertia", "true")]).await;
    let running = seen_on(&second, &world.admin).await;
    assert_eq!(running[0]["state"], "preparing", "{running}");
    shelf.put(PACKAGE, b"not the package".to_vec());
    shelf.hold_packages(false);

    let mut shown = Value::Null;
    eventually(async || {
        shown = seen_on(&second, &world.admin).await;
        shown[0]["state"] != "preparing"
    })
    .await;
    assert_eq!(shown[0]["state"], "refused", "{shown}");
    assert!(shown[0]["reason"].is_string(), "{shown}");
    assert_eq!(seen(&world, &world.admin).await, json!([]));
}

#[tokio::test]
async fn how_an_installation_ended_is_kept_once_the_database_is_back() {
    let (world, shelf) = stocked().await;
    let body = held(&world, &shelf).await;
    post(&world.app, &world.admin, body, &[("x-inertia", "true")]).await;
    let cloud = world.app.resolve::<Cloud>().await;
    aging::hide_installations(&cloud.owner, true)
        .await
        .expect("away");
    shelf.hold_packages(false);
    tokio::time::sleep(Duration::from_secs(25)).await;

    aging::hide_installations(&cloud.owner, false)
        .await
        .expect("back");

    let running = async || cloud.installations.state(TAIL).await.expect("state");
    eventually(async || running().await != Some(State::Running)).await;
}

#[tokio::test]
async fn a_node_that_still_has_to_load_an_app_says_that_it_gets_ready() {
    let (world, shelf) = stocked().await;
    let second = world.database.process().await;
    let offer = world.offer(TAIL).await;
    assert_eq!(world.take(TAIL, confirming(&offer)).await.0, 302);
    shelf.hold_packages(false);
    let held =
        acloud_core::testing::hold_table(&world.database.url, "plugin_component_generations")
            .await
            .expect("hold");

    let response = second
        .get("/apps/chain-tail")
        .acting_as(&world.member)
        .await;

    response.assert_ok();
    let name = response
        .assert_inertia()
        .component("plugins/View")
        .prop("preparing")
        .cloned();
    assert_eq!(name, Some(json!(TAIL)));
    drop(held);
}
