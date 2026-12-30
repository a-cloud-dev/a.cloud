use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::store_gallery::write_index;
use crate::component_http::store_world::Shelf;
use crate::component_http::world::World;
use crate::support;

const PLUGIN: &str = "page-probe";
const HOME: &str = "/apps/page-probe";
const ICON: &str = include_str!("../fixtures/page-probe/assets/icon.svg");

pub(super) async fn installed(package: Vec<u8>) -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish_packages(&[(format!("{PLUGIN}-0.1.0.acpkg"), package)]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    (world, shelf)
}

async fn shown(world: &World, account: &Account, path: &str, prop: &str) -> Value {
    let response = world
        .app
        .get(path)
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .await;
    response.assert_ok();
    response
        .assert_inertia()
        .component("plugins/View")
        .prop(prop)
        .cloned()
        .expect("a prop of the page")
}

async fn add(world: &World, title: &str) -> (u16, Option<String>) {
    let response = world
        .app
        .post(HOME)
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .json(json!({ "title": title }))
        .await;
    let location = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    (response.status().as_u16(), location)
}

async fn status(world: &World, account: &Account, path: &str) -> u16 {
    world
        .app
        .get(path)
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .await
        .status()
        .as_u16()
}

const PICTURE: &[u8] = b"not really a picture";

async fn upload(world: &World, account: &Account, name: &str) -> String {
    let response = world
        .app
        .post(format!("{HOME}/uploads?name={name}"))
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .header("content-type", "image/png")
        .body(PICTURE.to_vec())
        .await;
    response.assert_ok();
    let answer: Value = serde_json::from_str(&response.text()).expect("an upload");
    answer["id"].as_str().expect("the upload id").to_owned()
}

async fn submit(world: &World, account: &Account, path: &str, files: &str) -> u16 {
    world
        .app
        .post(path)
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .header("x-plugin-files", files)
        .json(json!({ "title": "With a file" }))
        .await
        .status()
        .as_u16()
}

async fn attaches_a_file(world: &World, other: &Account, note: &str) {
    let id = upload(world, &world.member, "a.png").await;
    let attach = format!("{note}/picture");
    assert_eq!(submit(world, other, HOME, &id).await, 422);
    assert_eq!(submit(world, &world.member, HOME, "unknown").await, 422);
    assert_eq!(submit(world, &world.member, HOME, &id).await, 302);
    assert_eq!(submit(world, &world.member, &attach, &id).await, 302);
    assert_eq!(submit(world, &world.member, &attach, &id).await, 422);

    let data = shown(world, &world.member, note, "data").await;
    assert_eq!(data["note"]["picture"], id.as_str());
    serves_the_file_to_its_viewer_only(world, other, note).await;
}

async fn serves_the_file_to_its_viewer_only(world: &World, other: &Account, note: &str) {
    let followed = world
        .app
        .get(note)
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("x-plugin-files", "claimed-before-the-redirect")
        .await;
    followed.assert_ok();
    let files = shown(world, &world.member, note, "files").await;
    let link = files["picture"].as_str().expect("the address of the file");
    assert!(link.starts_with(&format!("{HOME}/files/")), "{link}");
    let file = world.app.get(link).acting_as(&world.member).await;
    file.assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff");
    assert_eq!(file.text().as_bytes(), PICTURE);
    let policy = file.headers().get("content-security-policy");
    assert!(
        policy
            .and_then(|value| value.to_str().ok())
            .is_some_and(|policy| policy.starts_with("sandbox")),
        "{policy:?}"
    );
    assert_eq!(status(world, other, link).await, 404);
    let forged = link.replace("/inline/", "/download/");
    assert_eq!(status(world, &world.member, &forged).await, 403);
}

async fn keeps_data_out_of_the_address_bar(world: &World) {
    let count = format!("{HOME}/count");
    let asked = world
        .app
        .get(&count)
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("x-plugin-call", "1")
        .await;
    asked.assert_ok();
    assert!(asked.json()["data"].is_number());
    assert_eq!(status(world, &world.member, &count).await, 404);
}

async fn stamp(world: &World, held: bool) -> u16 {
    let request = world
        .app
        .get(format!("{HOME}/stamp"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("x-plugin-call", "1");
    let answer = if held {
        request.header("x-begun", "held").await
    } else {
        request.await
    };
    answer.status().as_u16()
}

async fn stamp_in_a_tab(world: &World, from: &str) -> u16 {
    let request = world.app.get(format!("{HOME}/stamp?form=1"));
    let request = request
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("sec-fetch-dest", "document")
        .header("referer", format!("https://cloud.example{from}"));
    request.await.status().as_u16()
}

async fn stores_nothing_on_reading_while_held_back(world: &World) {
    let count = async || {
        let data = shown(world, &world.member, HOME, "data").await;
        data["notes"].as_array().map(Vec::len)
    };
    let before = count().await;
    assert_eq!(stamp(world, true).await, 500);
    assert_eq!(stamp_in_a_tab(world, "/files").await, 500);
    assert_eq!(count().await, before);
    assert_eq!(stamp(world, false).await, 200);
    assert_eq!(count().await, before.map(|notes| notes + 1));
    stamp_in_a_tab(world, HOME).await;
    assert_eq!(count().await, before.map(|notes| notes + 2));
}

async fn serves_the_bundle_compressed(world: &World, bundle: &str) {
    for (accepts, coding) in [
        (Some("gzip, deflate, br"), Some("br")),
        (Some("gzip"), Some("gzip")),
        (None, None),
    ] {
        let request = world
            .app
            .get(bundle)
            .acting_as(&world.member)
            .header("x-acloud-zone", "admin");
        let response = match accepts {
            Some(accepts) => request.header("accept-encoding", accepts).await,
            None => request.await,
        };
        response
            .assert_ok()
            .assert_header("content-type", "application/octet-stream")
            .assert_header("vary", "accept-encoding")
            .assert_header("cache-control", "private, max-age=31536000, immutable");
        assert_eq!(response.header("content-encoding"), coding);
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a package built with fixtures/page-probe/build.sh"]
async fn a_page_of_a_plugin_shows_its_table_takes_a_form_and_keeps_others_out() {
    let path = std::env::var("ACLOUD_PAGE_PACKAGE").expect("ACLOUD_PAGE_PACKAGE");
    let package = std::fs::read(path).expect("the built package");
    let (world, _shelf) = installed(package).await;
    let other = support::member(&world.app, "page-other", false).await;

    let plugin = shown(&world, &world.member, HOME, "plugin").await;
    assert_eq!(plugin["name"], "Page probe");
    let data = shown(&world, &world.member, HOME, "data").await;
    assert_eq!(data["notes"], json!([]));

    let (refused, _) = add(&world, " ").await;
    assert_eq!(refused, 422);
    let (saved, location) = add(&world, "Lamp").await;
    assert_eq!((saved, location.as_deref()), (302, Some(HOME)));
    let data = shown(&world, &world.member, HOME, "data").await;
    assert_eq!(data["notes"][0]["title"], "Lamp");
    assert_eq!(data["notes"].as_array().map(Vec::len), Some(1));

    let one = format!("{HOME}/{}", data["notes"][0]["id"]);
    assert_eq!(status(&world, &world.member, &one).await, 200);
    assert_eq!(status(&world, &other, &one).await, 403);
    let others = shown(&world, &other, HOME, "data").await;
    assert_eq!(others["notes"], json!([]));

    attaches_a_file(&world, &other, &one).await;

    let logo = plugin["logo"].as_str().expect("the logo");
    let apps = shown(&world, &world.member, HOME, "installedApps").await;
    assert_eq!(
        apps,
        json!([{ "id": PLUGIN, "name": "Page probe", "logo": logo, "apps": [] }])
    );
    let file = world.app.get(logo).acting_as(&world.member).await;
    file.assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_header("x-content-type-options", "nosniff");
    assert_eq!(file.text(), ICON);
    let other_file = format!("{HOME}/logo/{}", "0".repeat(64));
    assert_eq!(status(&world, &world.member, &other_file).await, 404);
    let unsigned = world.app.get(logo).await.status();
    assert!(!unsigned.is_success(), "{unsigned}");

    let bundle = plugin["bundle"].as_str().expect("the bundle");
    serves_the_bundle_compressed(&world, bundle).await;
    keeps_data_out_of_the_address_bar(&world).await;
    stores_nothing_on_reading_while_held_back(&world).await;
    let forged = format!("{HOME}/bundle/{}.js", "0".repeat(64));
    assert_eq!(status(&world, &world.member, &forged).await, 404);
    assert_eq!(status(&world, &world.member, "/apps/absent").await, 404);
    let realm = world.app.get("/plugin-realm").await;
    realm.assert_ok();
    let policy = realm.headers().get("content-security-policy");
    assert!(
        policy
            .and_then(|value| value.to_str().ok())
            .is_some_and(|policy| policy.starts_with("sandbox allow-scripts; default-src 'none'")),
        "{policy:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_never_had_an_app_says_there_is_no_such_app() {
    let world = World::new().await;
    assert_eq!(status(&world, &world.member, "/apps/absent").await, 404);
}

#[test]
#[ignore = "writes the registry that resources/e2e/plugin-page.spec.ts serves"]
fn writes_the_registry_of_the_browser_test() {
    let variable = |name: &str| std::env::var(name).expect("the browser test sets it");
    let directory = std::path::PathBuf::from(variable("ACLOUD_E2E_REGISTRY"));
    let package = directory.join(format!("{PLUGIN}-0.1.0.acpkg"));
    std::fs::copy(variable("ACLOUD_PAGE_PACKAGE"), &package).expect("the built package");
    write_index(&directory, &variable("ACLOUD_E2E_REGISTRY_URL"), &[package]);
}

#[test]
#[ignore = "writes the registry that resources/e2e/beginning.spec.ts serves"]
fn puts_the_two_apps_of_the_browser_test_on_the_shelf() {
    let variable = |name: &str| std::env::var(name).expect("the browser test sets it");
    let directory = std::path::PathBuf::from(variable("ACLOUD_E2E_REGISTRY"));
    let packages = ["ACLOUD_LETTERS_PACKAGE", "ACLOUD_PLANNER_PACKAGE"].map(|name| {
        let built = std::path::PathBuf::from(variable(name));
        let package = directory.join(built.file_name().expect("a package"));
        std::fs::copy(built, &package).expect("the built package");
        package
    });
    write_index(&directory, &variable("ACLOUD_E2E_REGISTRY_URL"), &packages);
}
