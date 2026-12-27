use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{
    Release, Shelf, confirming, edges, picture, release, wanted,
};
use crate::component_http::world::World;

const TAIL: &str = "chain-tail";
const MIDDLE: &str = "chain-middle";
const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

fn tail(version: &'static str, scopes: &'static str, fixture: Fixture) -> Release {
    Release {
        scopes,
        ..release(TAIL, version, fixture)
    }
}

pub async fn stocked(releases: &[Release]) -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(releases);
    world.subscribe(&shelf).await;
    (world, shelf)
}

fn card<'a>(view: &'a Value, id: &str) -> &'a Value {
    view["apps"]
        .as_array()
        .expect("apps")
        .iter()
        .find(|app| app["id"] == id)
        .unwrap_or(&Value::Null)
}

#[tokio::test]
async fn an_app_is_found_installed_and_shown_with_its_own_artwork() {
    let mut pictured = release(TAIL, "1.0.0", Fixture::Tail);
    pictured
        .assets
        .push(("assets/screen.png", picture(640, 360)));
    let bare = release(MIDDLE, "1.0.0", Fixture::Middle);
    let (world, _shelf) = stocked(&[pictured, bare]).await;

    let view = world.page("/store", "store/Store", "view").await;
    assert_eq!(card(&view, TAIL)["name"], format!("App {TAIL}"));
    assert_eq!(card(&view, TAIL)["state"], "available");
    assert_eq!(card(&view, MIDDLE)["screenshot"], Value::Null);
    assert_eq!(view["highlight"]["id"], MIDDLE);
    let icon = card(&view, TAIL)["iconUrl"]
        .as_str()
        .expect("an icon")
        .to_owned();
    let shot = card(&view, TAIL)["screenshot"]["url"]
        .as_str()
        .expect("a screenshot")
        .to_owned();
    assert_served_sandboxed(&world, &icon, "image/svg+xml").await;
    assert_served_sandboxed(&world, &shot, "image/png").await;

    let page = world
        .page(
            &format!("/store/apps/{MIDDLE}?install=true"),
            "store/App",
            "app",
        )
        .await;
    assert_eq!(page["publisher"], "Unknown Maker");
    let reason = page["offer"]["blocked"].as_str().expect("blocked");
    assert!(reason.starts_with("no installed app provides "), "{reason}");

    world.take_offer(TAIL).await;
    world.take_offer(MIDDLE).await;
    let view = world
        .page("/store?section=installed", "store/Store", "view")
        .await;
    assert_eq!(card(&view, TAIL)["state"], "installed");
    assert_eq!(card(&view, MIDDLE)["state"], "installed");
    assert_eq!(card(&view, TAIL)["iconUrl"], Value::String(icon));
    let engine = assert_serving(&world).await;
    assert_eq!(engine["grants"].as_array().expect("grants").len(), 2);
    assert_eq!(engine["approvals"].as_array().expect("approvals").len(), 1);
    assert_members_are_refused(&world, &view).await;
}

#[tokio::test]
async fn an_app_shows_the_licences_it_was_packed_with() {
    const TEXTS: &str = "Open source software in chain-tail";
    let mut packed = release(TAIL, "1.0.0", Fixture::Tail);
    packed
        .assets
        .push(("THIRD-PARTY-LICENCES.txt", TEXTS.as_bytes().to_vec()));
    let bare = release(MIDDLE, "1.0.0", Fixture::Middle);
    let (world, _shelf) = stocked(&[packed, bare]).await;

    world.take_offer(TAIL).await;

    let shown = |id: &str| {
        let path = format!("/store/apps/{id}");
        let world = &world;
        async move { world.page(&path, "store/App", "app").await["licencesUrl"].clone() }
    };
    assert_eq!(shown(MIDDLE).await, Value::Null);
    let address = shown(TAIL).await;
    let address = address.as_str().expect("an address");
    assert_served_sandboxed(&world, address, "text/plain; charset=utf-8").await;
    let served = world
        .app
        .get(address)
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin")
        .await;
    assert_eq!(served.text(), TEXTS);
}

async fn assert_served_sandboxed(world: &World, url: &str, media_type: &str) {
    let served = world
        .app
        .get(url)
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin")
        .await;
    served.assert_ok();
    let header = |name: &str| {
        served
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    assert_eq!(header("content-type").as_deref(), Some(media_type));
    assert_eq!(header("x-content-type-options").as_deref(), Some("nosniff"));
    assert_eq!(header("content-security-policy").as_deref(), Some(POLICY));
}

async fn assert_serving(world: &World) -> Value {
    let engine = world.engine(&world.app, "").await;
    assert_eq!(
        engine["runtime"]["serving"],
        engine["runtime"]["active"]["generation"]
    );
    engine
}

async fn assert_members_are_refused(world: &World, view: &Value) {
    let member = |path: String| {
        world
            .app
            .get(path)
            .acting_as(&world.member)
            .header("x-acloud-zone", "admin")
    };
    for path in [
        "/store".to_owned(),
        format!("/store/apps/{TAIL}"),
        format!("/admin/apps/{TAIL}"),
        icon_of(view),
    ] {
        assert_eq!(member(path.clone()).await.status(), 403, "{path}");
    }
    let refused = world
        .app
        .post(format!("/store/apps/{TAIL}/install"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .json(json!({}))
        .await;
    assert_eq!(refused.status(), 403);
}

fn icon_of(view: &Value) -> String {
    card(view, TAIL)["iconUrl"]
        .as_str()
        .expect("icon")
        .to_owned()
}

#[tokio::test]
async fn anything_else_than_what_was_shown_is_refused_and_stores_nothing() {
    let (world, _shelf) = stocked(&[tail(
        "1.0.0",
        r#""acloud:platform/config", "acloud:platform/identity""#,
        Fixture::Tail,
    )])
    .await;
    let offer = world.offer(TAIL).await;
    let shown = confirming(&offer);
    let before = world.traces().await;

    let mut fewer = shown.clone();
    fewer["permissions"].as_array_mut().expect("list").pop();
    let mut more = shown.clone();
    more["permissions"]
        .as_array_mut()
        .expect("list")
        .push(json!({"capability": "acloud:platform/jobs", "resource": null}));
    let mut stale = shown.clone();
    stale["expectedRevision"] = json!(offer["revision"].as_i64().expect("revision") + 1);
    for request in [fewer, more, stale] {
        let (status, body) = world.take(TAIL, request).await;
        assert_eq!(status, 409, "{body}");
        let current: Value = serde_json::from_str(&body).expect("the current offer");
        assert_eq!(current["permissions"], offer["permissions"]);
    }
    let mut other = shown;
    other["sha256"] = json!("0".repeat(64));
    let (status, body) = world.take(TAIL, other).await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(world.traces().await, before);
}

#[tokio::test]
async fn an_update_names_what_is_new_turns_on_openly_and_can_go_back() {
    let (world, shelf) = stocked(&[
        tail("1.0.0", r#""acloud:platform/config""#, Fixture::Tail),
        release(MIDDLE, "1.0.0", Fixture::Middle),
    ])
    .await;
    world.take_offer(TAIL).await;
    world.take_offer(MIDDLE).await;
    shelf.publish(&[
        tail(
            "2.0.0",
            r#""acloud:platform/config", "acloud:platform/identity""#,
            Fixture::UpgradedTail,
        ),
        release(MIDDLE, "1.0.0", Fixture::Middle),
    ]);
    world.sync().await;
    let (status, body) = world
        .admin_send(
            "PUT",
            &format!("/admin/apps/{TAIL}/enabled"),
            json!({"enabled": false}),
        )
        .await;
    assert_eq!(status, 302, "{body}");

    let view = world
        .page("/store?section=updates", "store/Store", "view")
        .await;
    assert_eq!(view["updates"], 1);
    assert_eq!(card(&view, TAIL)["isOff"], true);
    let offer = world.offer(TAIL).await;
    assert_eq!(offer["turnsOn"], true);
    assert_eq!(offer["isAskingForMore"], true);
    assert_eq!(
        offer["permissions"][0]["permission"]["capability"],
        "acloud:platform/identity"
    );
    assert_eq!(offer["permissions"][0]["isNew"], true);
    assert_eq!(offer["permissions"][1]["isNew"], false);
    world.take_offer(TAIL).await;

    assert_goes_back(&world).await;
}

async fn assert_goes_back(world: &World) {
    let app = world
        .page(&format!("/admin/apps/{TAIL}"), "admin/App", "app")
        .await;
    assert_eq!(app["isEnabled"], true);
    assert_eq!(app["versions"][0]["version"], "2.0.0");
    assert_eq!(app["versions"][0]["isCurrent"], true);
    let older = &app["versions"][1];
    let back = json!({
        "digest": older["digest"],
        "expectedRevision": app["revision"],
        "permissions": wanted(older),
        "connections": edges(older),
    });
    let (status, body) = world
        .admin_send("POST", &format!("/admin/apps/{TAIL}/version"), back)
        .await;
    assert_eq!(status, 302, "{body}");
    let app = world
        .page(&format!("/admin/apps/{TAIL}"), "admin/App", "app")
        .await;
    assert_eq!(app["versions"][1]["isCurrent"], true);
    assert_serving(world).await;
}

#[tokio::test]
async fn one_bad_picture_loses_only_that_picture_and_the_sync_says_which() {
    let ids = ["wrong-hash", "too-large", "wrong-type", "missing", "good"];
    let releases = ids.map(|id| release(id, "1.0.0", Fixture::Tail));
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&releases);
    let icon = |id: &str| format!("/{id}/1.0.0/assets/icon.svg");
    shelf.put(&icon("wrong-hash"), b"<svg viewBox=\"0 0 1 1\"/>".to_vec());
    shelf.put(&icon("too-large"), vec![b' '; 70 * 1024]);
    shelf.put(&icon("wrong-type"), picture(128, 128));
    shelf.files.write().expect("files").remove(&icon("missing"));
    world.subscribe(&shelf).await;

    let view = world.page("/store", "store/Store", "view").await;
    for id in ids {
        assert_eq!(card(&view, id)["id"], id, "the catalog stays whole");
        assert_eq!(card(&view, id)["iconUrl"].is_string(), id == "good", "{id}");
    }
    assert_eq!(view["unreachable"], json!(["Fixtures"]));
    let store = world.sync().await;
    let report = store["registries"]
        .as_array()
        .expect("registries")
        .iter()
        .find(|registry| registry["id"] == "fixtures")
        .and_then(|registry| registry["syncError"].as_str())
        .expect("a reason");
    for id in &ids[..4] {
        assert!(report.contains(id), "{id} is missing in {report}");
    }
    assert!(!report.contains("good:"), "{report}");

    shelf.files.write().expect("files").clear();
    let (status, body) = world
        .admin_send("POST", "/admin/store/registries/fixtures/sync", json!({}))
        .await;
    assert_eq!(status, 422, "{body}");
    let view = world.page("/store", "store/Store", "view").await;
    assert_eq!(view["unreachable"], json!(["Fixtures"]));
    assert!(
        card(&view, "good")["iconUrl"].is_string(),
        "kept from before"
    );
}
