use std::sync::Arc;

use acloud_base::secret::unix_now;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store::stocked;
use crate::component_http::store_world::{REGISTRY, Shelf, confirming, edges, release, wanted};
use crate::component_http::world::World;

const APP: &str = "chain-tail";

fn withdraw(shelf: &Shelf, versions: &Value, action: &str) {
    let entry = json!({
        "id": APP, "versions": versions, "action": action,
        "reason": { "en": "It loses mail.", "de": "Sie verliert Nachrichten." },
    });
    shelf.announce(&[("withdrawn", json!([entry]))]);
}

async fn managed(world: &World) -> Value {
    let path = format!("/admin/apps/{APP}");
    world.page(&path, "admin/App", "app").await
}

async fn turned_on(world: &World, despite: Option<&str>) -> (u16, String) {
    let path = format!("/admin/apps/{APP}/enabled");
    let body = json!({ "enabled": true, "despiteWithdrawal": despite });
    world.admin_send("PUT", &path, body).await
}

async fn said_after_sync(world: &World) -> String {
    let path = format!("/admin/store/registries/{REGISTRY}/sync");
    world.admin_send("POST", &path, json!({})).await;
    let store = world.page("/admin/store", "admin/Store", "store").await;
    let all = store["registries"].as_array().expect("registries");
    let ours = all.iter().find(|one| one["id"] == REGISTRY).expect("ours");
    ours["syncError"].as_str().unwrap_or_default().to_owned()
}

#[tokio::test]
async fn a_stopped_app_goes_off_says_why_and_starts_only_after_a_clear_yes() {
    let (world, shelf) = stocked(&[release(APP, "1.0.0", Fixture::Tail)]).await;
    world.take_offer(APP).await;
    withdraw(&shelf, &json!(["1.0.0"]), "stop");

    assert_eq!(said_after_sync(&world).await, "");

    let app = managed(&world).await;
    assert_eq!(app["isEnabled"], false);
    let expected = json!({
        "version": "1.0.0", "reason": "It loses mail.", "isStopped": true, "isOverruled": false,
    });
    assert_eq!(app["withdrawn"], expected);
    let (status, body) = turned_on(&world, None).await;
    assert_eq!(status, 422, "{body}");
    let (status, body) = turned_on(&world, Some("0.9.0")).await;
    assert_eq!(status, 422, "{body}");
    assert_eq!(managed(&world).await["isEnabled"], false);

    let (status, body) = turned_on(&world, Some("1.0.0")).await;
    assert_eq!(status, 302, "{body}");
    world.sync().await;
    let app = managed(&world).await;
    assert_eq!(app["isEnabled"], true);
    assert_eq!(app["withdrawn"]["isOverruled"], true);
}

#[tokio::test]
async fn a_withdrawn_version_is_not_offered_and_nobody_goes_back_to_it() {
    let (world, shelf) = stocked(&[release(APP, "1.0.0", Fixture::Tail)]).await;
    world.take_offer(APP).await;
    shelf.publish(&[release(APP, "2.0.0", Fixture::UpgradedTail)]);
    world.sync().await;
    world.take_offer(APP).await;
    let older = managed(&world).await["versions"][1].clone();
    withdraw(&shelf, &json!(["1.0.0"]), "warn");
    world.sync().await;

    let app = managed(&world).await;

    assert_eq!(app["withdrawn"], Value::Null);
    assert_eq!(app["versions"][1]["unusable"], "withdrawn");
    let back = json!({
        "digest": older["digest"], "expectedRevision": app["revision"],
        "permissions": wanted(&older), "connections": edges(&older),
    });
    let path = format!("/admin/apps/{APP}/version");
    let (status, body) = world.admin_send("POST", &path, back).await;
    assert_eq!(status, 422, "{body}");
    assert!(body.contains("withdrew"), "{body}");

    shelf.publish(&[release(APP, "3.0.0", Fixture::Tail)]);
    withdraw(&shelf, &json!(["3.0.0"]), "warn");
    world.sync().await;
    let path = format!("/store/apps/{APP}");
    let shown = world.page(&path, "store/App", "app").await;
    assert_eq!(shown["card"]["state"], "installed");
    assert_eq!(shown["card"]["version"], "2.0.0");
}

async fn stopped_while_taking(world: Arc<World>, shelf: &Shelf, version: &str) {
    let offer = world.offer(APP).await;
    shelf.hold_packages(true);
    let before = shelf.downloads();
    let taking = tokio::spawn({
        let world = Arc::clone(&world);
        async move { world.take(APP, confirming(&offer)).await }
    });
    while shelf.downloads() == before {
        tokio::task::yield_now().await;
    }
    withdraw(shelf, &json!([version]), "stop");
    world.sync().await;
    shelf.hold_packages(false);

    let (status, body) = taking.await.expect("the installation");

    assert_eq!(status, 422, "{body}");
    assert!(body.contains("withdrew"), "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_that_arrives_during_an_installation_or_an_update_wins() {
    let (world, shelf) = stocked(&[release(APP, "1.0.0", Fixture::Tail)]).await;
    let world = Arc::new(world);

    stopped_while_taking(Arc::clone(&world), &shelf, "1.0.0").await;

    let shown = world.page("/store", "store/Store", "view").await;
    assert_eq!(shown["apps"], json!([]));
    shelf.announce(&[("withdrawn", json!([]))]);
    world.sync().await;
    world.take_offer(APP).await;
    shelf.publish(&[release(APP, "2.0.0", Fixture::UpgradedTail)]);
    world.sync().await;

    stopped_while_taking(Arc::clone(&world), &shelf, "2.0.0").await;

    let app = managed(&world).await;
    assert_eq!(app["installedVersion"], "1.0.0");
    assert_eq!(app["isEnabled"], true);
}

#[tokio::test]
async fn a_list_that_is_older_or_cannot_be_understood_changes_nothing_and_says_so() {
    let (world, shelf) = stocked(&[release(APP, "1.0.0", Fixture::Tail)]).await;
    world.take_offer(APP).await;
    let now = unix_now();
    withdraw(&shelf, &json!("all"), "stop");
    shelf.announce(&[("generated_at", json!(now))]);
    assert_eq!(said_after_sync(&world).await, "");
    assert_eq!(managed(&world).await["isEnabled"], false);

    for (generated_at, withdrawn, said) in [
        (json!(now - 1), json!([]), "registry_index_older"),
        (Value::Null, json!([]), "registry_index_undated"),
        (json!(4_070_908_800_i64), json!([]), "registry_index_future"),
        (json!(now), json!([{ "id": APP }]), "not readable"),
    ] {
        shelf.announce(&[("generated_at", generated_at), ("withdrawn", withdrawn)]);

        let found = said_after_sync(&world).await;

        assert!(found.contains(said), "{said}: {found}");
        assert_eq!(managed(&world).await["withdrawn"]["isStopped"], true);
    }
    shelf.announce(&[("generated_at", json!(now + 1)), ("withdrawn", json!([]))]);
    assert_eq!(said_after_sync(&world).await, "");
    assert_eq!(managed(&world).await["withdrawn"], Value::Null);
}
