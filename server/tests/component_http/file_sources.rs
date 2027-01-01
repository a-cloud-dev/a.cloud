use acloud_base::secret::unix_now;
use serde_json::{Value, json};

use crate::component_http::apps_from_file::{file, opened};
use crate::component_http::managed::harbour;
use crate::component_http::store_world::{REGISTRY, Shelf};
use crate::component_http::world::World;

const HARBOUR: &str = "harbour";
const TOKEN: &str = "read-me-9-and-tell-nobody";

async fn adopted(world: &World, key: &str, what: Value) {
    let (status, answer) = world.tell(key, "/manage/v1/adopt", what).await;
    assert_eq!(status, 204, "{answer}");
}

fn withdraw(shelf: &Shelf, version: &str, action: &str) {
    let entry = json!({
        "id": HARBOUR, "versions": [version], "action": action,
        "reason": { "en": "It loses entries." },
    });
    shelf.announce(&[("withdrawn", json!([entry]))]);
}

async fn refused(world: &World, key: &str, path: &str, wanted: &Value) -> String {
    let mut body = json!({ "wanted": wanted });
    if path.ends_with("apply") {
        body["seen"] = json!("an earlier plan");
    }
    let (status, answer) = world.tell(key, path, body).await;
    assert_eq!(status, 422, "{path}: {answer}");
    answer["sentence"].as_str().unwrap_or_default().to_owned()
}

async fn refused_twice(world: &World, key: &str, wanted: &Value) -> String {
    let planned = refused(world, key, "/manage/v1/plan", wanted).await;
    let applied = refused(world, key, "/manage/v1/apply", wanted).await;
    assert_eq!(planned, applied);
    planned
}

async fn emergency(world: &World, method: &str, body: Value) {
    let path = format!("/admin/apps/{HARBOUR}/emergency");
    let (status, body) = world.admin_send(method, &path, body).await;
    assert_eq!(status, 302, "{body}");
}

async fn is_on(world: &World) -> bool {
    let path = format!("/admin/apps/{HARBOUR}");
    let app = world.page(&path, "admin/App", "app").await;
    app["isEnabled"] == true
}

#[tokio::test]
async fn a_file_reads_a_private_source_with_the_token_of_the_administrator() {
    let (world, shelf, key) = opened().await;
    shelf.door.asks_for(TOKEN);
    world.subscribe(&shelf).await;
    let wanted = file(&shelf, "1.0.0");
    adopted(
        &world,
        &key,
        json!({ "set": "office", "sources": [REGISTRY], "apps": [] }),
    )
    .await;
    let told = refused(&world, &key, "/manage/v1/plan", &wanted).await;
    assert!(told.contains(REGISTRY), "{told}");
    let path = format!("/admin/store/registries/{REGISTRY}/token");
    let (status, body) = world
        .admin_send("PUT", &path, json!({ "token": TOKEN }))
        .await;
    assert_eq!(status, 302, "{body}");
    shelf.door.heard();

    let done = world.applied(&key, &wanted).await;

    assert!(!done.to_string().contains(TOKEN));
    let bearer = Some(format!("Bearer {TOKEN}"));
    let heard = shelf.door.heard();
    assert!(heard.iter().any(|(path, _)| path.ends_with(".acpkg")));
    assert!(heard.iter().all(|(_, one)| *one == bearer), "{heard:?}");

    let elsewhere = Shelf::open().await;
    elsewhere.publish(&[harbour("1.1.0")]);
    let plan = world.planned(&key, &file(&elsewhere, "1.1.0")).await;
    assert_eq!(plan["apps"][0]["action"], "update", "{plan}");
    assert_eq!(
        plan["notes"],
        json!([
            "The source fixtures moves to another host. Its read token is deleted. An administrator has to enter one for the new place if it needs one."
        ])
    );
    let heard = elsewhere.door.heard();
    assert!(!heard.is_empty());
    assert!(heard.iter().all(|(_, one)| one.is_none()), "{heard:?}");
}

#[tokio::test]
async fn a_file_sends_the_token_only_to_the_kept_address() {
    let (world, shelf, key) = opened().await;
    shelf.door.asks_for(TOKEN);
    world.subscribe(&shelf).await;
    let path = format!("/admin/store/registries/{REGISTRY}/token");
    let token = json!({ "token": TOKEN });
    let (status, body) = world.admin_send("PUT", &path, token).await;
    assert_eq!(status, 302, "{body}");
    let what = json!({ "set": "office", "sources": [REGISTRY], "apps": [] });
    adopted(&world, &key, what).await;
    shelf.door.heard();
    let mut wanted = file(&shelf, "1.0.0");
    let elsewhere = format!("{}/of-a-neighbour/index.json", shelf.url);
    wanted["sources"][REGISTRY]["url"] = json!(elsewhere);

    let told = refused(&world, &key, "/manage/v1/plan", &wanted).await;

    assert!(told.contains("cannot be read"), "{told}");
    let heard = shelf.door.heard();
    assert!(!heard.is_empty());
    assert!(heard.iter().all(|(_, one)| one.is_none()), "{heard:?}");
}

#[tokio::test]
async fn a_file_updates_an_app_only_from_the_source_it_came_from() {
    let (world, shelf, key) = opened().await;
    let mut wanted = file(&shelf, "1.0.0");
    world.applied(&key, &wanted).await;
    let other = Shelf::open().await;
    other.publish(&[harbour("1.0.0"), harbour("9.0.0")]);
    wanted["sources"]["another-shop"] = json!({
        "name": "Another shop", "url": format!("{}/index.json", other.url),
        "public_key": other.key(),
    });

    for version in ["1.0.0", "9.0.0"] {
        wanted["apps"][HARBOUR]["version"] = json!(version);
        wanted["apps"][HARBOUR]["source"] = json!("another-shop");
        let told = refused_twice(&world, &key, &wanted).await;
        assert!(told.contains("only gets versions from there"), "{told}");
    }
    wanted["apps"][HARBOUR]["source"] = Value::Null;
    let told = refused_twice(&world, &key, &wanted).await;
    assert!(told.contains("9.0.0 is in no source"), "{told}");
    wanted["apps"][HARBOUR]["version"] = json!("1.1.0");
    let done = world.applied(&key, &wanted).await;
    assert_eq!(done["apps"][0]["action"], "update", "{done}");
}

#[tokio::test]
async fn an_app_that_several_sources_list_needs_the_name_of_one() {
    let (world, shelf, key) = opened().await;
    world.without_the_store_on_the_internet().await;
    let mut wanted = file(&shelf, "1.2.0");
    shelf.publish(&[harbour("1.0.0"), harbour("1.2.0")]);
    let other = Shelf::open().await;
    other.publish(&[harbour("1.2.0")]);
    wanted["sources"]["another-shop"] = json!({
        "name": "Another shop", "url": format!("{}/index.json", other.url),
        "public_key": other.key(),
    });
    wanted["apps"][HARBOUR]["source"] = Value::Null;
    let every = json!([{ "id": HARBOUR, "versions": "all", "action": "stop" }]);

    let both = "Several sources list harbour: another-shop, fixtures. Name one with source.";
    assert_eq!(refused_twice(&world, &key, &wanted).await, both);
    withdraw(&shelf, "1.2.0", "stop");
    assert_eq!(refused_twice(&world, &key, &wanted).await, both);
    shelf.publish(&[harbour("1.0.0")]);
    assert_eq!(refused_twice(&world, &key, &wanted).await, both);
    shelf.publish(&[]);
    shelf.announce(&[("withdrawn", every)]);
    assert_eq!(refused_twice(&world, &key, &wanted).await, both);

    wanted["apps"][HARBOUR]["source"] = json!("another-shop");
    let plan = world.planned(&key, &wanted).await;
    assert_eq!(plan["apps"][0]["source"], "another-shop", "{plan}");
}

#[tokio::test]
async fn the_settings_of_an_app_that_several_sources_list_are_read_from_none() {
    let (world, shelf, key) = opened().await;
    world.without_the_store_on_the_internet().await;
    world.subscribe(&shelf).await;
    let other = Shelf::open().await;
    other.publish(&[harbour("9.0.0")]);
    let entry = json!({
        "name": "Another shop", "url": format!("{}/index.json", other.url),
        "publicKeyEd25519": other.key(),
    });
    let (status, body) = world
        .admin_send("POST", "/admin/store/registries", entry)
        .await;
    assert_eq!(status, 302, "{body}");

    let (status, answer) = world
        .ask(&key, &format!("/manage/v1/apps/{HARBOUR}/settings"))
        .await;

    assert_eq!(status, 422, "{answer}");
    let told = answer["sentence"].as_str().unwrap_or_default();
    assert!(told.starts_with("Several sources list harbour"), "{told}");
}

#[tokio::test]
async fn a_file_installs_no_withdrawn_version_and_reads_no_older_list() {
    let (world, shelf, key) = opened().await;
    shelf.announce(&[("generated_at", json!(unix_now()))]);
    world.applied(&key, &file(&shelf, "1.0.0")).await;
    world.sync().await;

    withdraw(&shelf, "1.1.0", "warn");
    let told = refused_twice(&world, &key, &file(&shelf, "1.1.0")).await;
    assert_eq!(
        told,
        "The source fixtures withdrew harbour 1.1.0. Take another version."
    );
    let same = world.planned(&key, &file(&shelf, "1.0.0")).await;
    assert_eq!(same["isChanging"], false, "{same}");

    shelf.publish(&[harbour("1.0.0"), harbour("1.1.0")]);
    shelf.announce(&[("generated_at", json!(unix_now() - 60))]);
    let told = refused_twice(&world, &key, &file(&shelf, "1.1.0")).await;
    assert!(told.contains("older than the one already read"), "{told}");
}

#[tokio::test]
async fn a_key_never_starts_a_version_its_source_stopped_not_even_after_an_emergency() {
    let (world, shelf, key) = opened().await;
    let mut wanted = file(&shelf, "1.0.0");
    world.applied(&key, &wanted).await;
    withdraw(&shelf, "1.0.0", "stop");
    world.sync().await;
    assert!(!is_on(&world).await);

    let told = refused_twice(&world, &key, &wanted).await;
    assert!(told.contains("withdrew version 1.0.0"), "{told}");

    let stop = json!({ "reason": "loses entries", "withdraw": { "kind": "app" } });
    emergency(&world, "POST", stop).await;
    refused_twice(&world, &key, &wanted).await;
    let body = json!({ "wanted": file(&shelf, "1.1.0") });
    let (status, answer) = world.tell(&key, "/manage/v1/plan", body).await;
    assert_eq!((status, &answer["code"]), (409, &json!("stopped")));
    emergency(&world, "DELETE", json!({})).await;
    refused_twice(&world, &key, &wanted).await;
    assert!(!is_on(&world).await);

    wanted["apps"][HARBOUR]["enabled"] = json!(false);
    let plan = world.planned(&key, &wanted).await;
    let notes = plan["apps"][0]["notes"].to_string();
    assert!(
        notes.contains("Its source withdrew version 1.0.0"),
        "{plan}"
    );
    wanted["apps"][HARBOUR]["enabled"] = json!(true);
    wanted["apps"][HARBOUR]["version"] = json!("1.1.0");
    world.applied(&key, &wanted).await;
    assert!(is_on(&world).await);
}
