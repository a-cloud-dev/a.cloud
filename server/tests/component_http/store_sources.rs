use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store::stocked;
use crate::component_http::store_world::{REGISTRY, Release, Shelf, confirming, release};
use crate::component_http::world::World;

const APP: &str = "chain-tail";
const OTHER: &str = "another-shop";

async fn another_shop(world: &World, version: &'static str) -> Shelf {
    let shelf = Shelf::signed_by(7).await;
    shelf.publish(&[release(APP, version, Fixture::Tail)]);
    let entry = json!({
        "name": "Another shop",
        "url": format!("{}/index.json", shelf.url),
        "publicKeyEd25519": shelf.key(),
    });
    let (status, body) = world
        .admin_send("POST", "/admin/store/registries", entry)
        .await;
    assert_eq!(status, 302, "{body}");
    let trust = format!("/admin/store/registries/{OTHER}/component-trust");
    let (status, body) = world
        .admin_send("PUT", &trust, json!({ "trusted": true }))
        .await;
    assert_eq!(status, 302, "{body}");
    shelf
}

async fn shown(world: &World, query: &str) -> Value {
    let path = format!("/store/apps/{APP}{query}");
    world.page(&path, "store/App", "app").await
}

fn names(app: &Value) -> Vec<(&str, &str)> {
    let sources = app["sources"].as_array().expect("sources");
    sources
        .iter()
        .map(|one| {
            let text = |field: &str| one[field].as_str().unwrap_or_default();
            (text("name"), text("version"))
        })
        .collect()
}

#[tokio::test]
async fn an_app_of_two_sources_waits_for_a_choice_between_them() {
    let (world, _shelf) = stocked(&[release(APP, "1.0.0", Fixture::Tail)]).await;
    assert_eq!(shown(&world, "").await["sources"], json!([]));
    let other = another_shop(&world, "9.0.0").await;

    let undecided = shown(&world, "?install=true").await;

    assert_eq!(undecided["offer"], Value::Null);
    assert_eq!(undecided["card"]["mustChooseSource"], true);
    let mut offered = names(&undecided);
    offered.sort_unstable();
    assert_eq!(offered, [("Another shop", "9.0.0"), ("Fixtures", "1.0.0")]);
    let address = format!("{}/index.json", other.url);
    let sources = undecided["sources"].as_array().expect("sources");
    assert!(sources.iter().any(|one| one["url"] == address.as_str()));

    let chosen = shown(&world, &format!("?source={OTHER}&install=true")).await;
    assert_eq!(chosen["source"], "Another shop");
    assert_eq!(chosen["card"]["version"], "9.0.0");
    assert_eq!(chosen["offer"]["registryId"], OTHER);
    let (status, body) = world.take(APP, confirming(&chosen["offer"])).await;
    assert_eq!(status, 302, "{body}");

    let installed = shown(&world, "").await;
    assert_eq!(installed["card"]["state"], "installed");
    assert_eq!(installed["card"]["version"], "9.0.0");
    assert_eq!(installed["card"]["mustChooseSource"], false);
    assert_eq!(installed["sources"], json!([]));
}

#[tokio::test]
async fn an_installed_app_is_updated_only_by_the_source_it_came_from() {
    let (world, shelf) = stocked(&[release(APP, "1.0.0", Fixture::Tail)]).await;
    let _other = another_shop(&world, "9.0.0").await;
    let foreign = shown(&world, &format!("?source={OTHER}&install=true")).await["offer"].clone();
    let ours = shown(&world, &format!("?source={REGISTRY}&install=true")).await["offer"].clone();
    let (status, body) = world.take(APP, confirming(&ours)).await;
    assert_eq!(status, 302, "{body}");

    let after = shown(&world, &format!("?source={OTHER}&install=true")).await;

    assert_eq!(after["card"]["state"], "installed");
    assert_eq!(after["card"]["version"], "1.0.0");
    assert_eq!(after["offer"], Value::Null);
    let (status, body) = world.take(APP, confirming(&foreign)).await;
    assert_eq!(status, 409, "{body}");

    shelf.publish(&[release(APP, "1.1.0", Fixture::Tail)]);
    world.sync().await;
    let update = shown(&world, "?install=true").await;
    assert_eq!(update["card"]["state"], "update");
    assert_eq!(update["offer"]["registryId"], REGISTRY);
}

#[tokio::test]
async fn an_entry_with_a_name_no_app_can_have_is_left_out_and_reported() {
    let (world, shelf) = stocked(&[
        release(APP, "1.0.0", Fixture::Tail),
        release("chain-middle", "1.0.0", Fixture::Middle),
    ])
    .await;
    for wrong in ["chain_middle", "files", "../chain-middle", APP] {
        shelf.publish(&[
            release(APP, "1.0.0", Fixture::Tail),
            release("chain-middle", "1.0.0", Fixture::Middle),
        ]);
        shelf.relist("chain-middle", &[("id", json!(wrong))]);

        let store = world.sync().await;

        let sources = store["registries"].as_array().expect("registries");
        let ours = sources.iter().find(|one| one["id"] == REGISTRY);
        let said = ours.expect("ours")["syncError"]
            .as_str()
            .unwrap_or_default();
        assert!(said.starts_with(&format!("{wrong}: ")), "{wrong}: {said}");
        let view = world.page("/store", "store/Store", "view").await;
        let apps = view["apps"].as_array().expect("apps");
        let listed: Vec<&str> = apps.iter().filter_map(|app| app["id"].as_str()).collect();
        assert_eq!(listed, [APP], "{wrong}");
    }
}

#[tokio::test]
async fn a_source_with_several_versions_offers_the_newest_that_is_not_withdrawn() {
    let versions = ["1.1.0", "1.10.0", "1.9.0"];
    let (world, shelf) =
        stocked(&versions.map(|version| release(APP, version, Fixture::Tail))).await;

    let newest = shown(&world, "").await;

    assert_eq!(newest["card"]["version"], "1.10.0");
    assert_eq!(newest["card"]["mustChooseSource"], false);
    let entry = json!({ "id": APP, "versions": ["1.10.0"], "action": "warn" });
    shelf.announce(&[("withdrawn", json!([entry]))]);
    world.sync().await;
    assert_eq!(shown(&world, "").await["card"]["version"], "1.9.0");
}

fn needing(version: &'static str, needs_cloud: &'static str) -> Release {
    Release {
        needs_cloud,
        ..release(APP, version, Fixture::Tail)
    }
}

#[tokio::test]
async fn the_newest_version_that_fits_this_cloud_goes_before_a_newer_one() {
    let versions = [
        needing("2.0.0", "99.0.0"),
        needing("1.9.1", "0.7.0"),
        needing("1.9.0", "0.7.0"),
    ];
    let (world, shelf) = stocked(&versions).await;
    let gone = |versions: Value| json!([{ "id": APP, "versions": versions, "action": "warn" }]);

    for (withdrawn, version, needs) in [
        (json!(["1.9.0"]), "1.9.1", Value::Null),
        (json!(["1.9.1"]), "1.9.0", Value::Null),
        (json!(["1.9.0", "1.9.1"]), "2.0.0", json!("99.0.0")),
    ] {
        shelf.announce(&[("withdrawn", gone(withdrawn))]);
        world.sync().await;

        let card = shown(&world, "").await["card"].clone();

        assert_eq!(
            (&card["version"], &card["needsCloud"]),
            (&json!(version), &needs)
        );
    }
}

#[tokio::test]
async fn an_early_version_is_offered_only_to_whoever_runs_one() {
    let early = release(APP, "2.0.0-beta.1", Fixture::Tail);
    let (world, shelf) = stocked(&[early]).await;
    assert_eq!(shown(&world, "").await["card"]["version"], "2.0.0-beta.1");
    let all = [
        release(APP, "2.0.0-beta.2", Fixture::UpgradedTail),
        release(APP, "2.0.0-beta.1", Fixture::Tail),
        release(APP, "1.9.0", Fixture::Tail),
    ];
    shelf.publish(&all);
    world.sync().await;
    assert_eq!(shown(&world, "").await["card"]["version"], "1.9.0");
    let entry = json!({ "id": APP, "versions": ["1.9.0"], "action": "warn" });
    shelf.announce(&[("withdrawn", json!([entry]))]);
    world.sync().await;
    let store = world.page("/store", "store/Store", "view").await;
    assert_eq!(store["apps"], json!([]));

    shelf.publish(&all[1..2]);
    world.sync().await;
    world.take_offer(APP).await;
    shelf.publish(&all);
    world.sync().await;

    let card = shown(&world, "").await["card"].clone();
    assert_eq!(card["state"], "update");
    assert_eq!(card["version"], "2.0.0-beta.2");
}

#[tokio::test]
async fn the_page_of_trust_calls_an_app_by_its_name_in_the_language_of_the_reader() {
    let (world, _shelf) = stocked(&[release(APP, "1.0.0", Fixture::Tail)]).await;
    world.take_offer(APP).await;

    for (language, expected) in [("en", "App chain-tail"), ("de", "Programm chain-tail")] {
        let response = world
            .app
            .get("/admin/store")
            .acting_as(&world.admin)
            .header("x-acloud-zone", "admin")
            .header("accept-language", language)
            .await;
        response.assert_ok();
        let page = response.assert_inertia();
        let engine = page.prop("engine").expect("the page of trust");

        assert_eq!(engine["versions"][0]["name"], expected);
    }
}
