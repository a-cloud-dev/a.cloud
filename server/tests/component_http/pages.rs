use acloud_plugins::sdk::build_signed_registry_index;
use acloud_plugins::sign_bytes;
use app::support::Account;
use ed25519_dalek::SigningKey;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::store_world::Shelf;
use crate::component_http::world::World;
use crate::support;

const PLUGIN: &str = "page-probe";
const HOME: &str = "/apps/page-probe";
const ICON: &str = include_str!("../fixtures/page-probe/assets/icon.svg");

async fn installed(package: Vec<u8>) -> (World, Shelf) {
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

    let upload = world
        .app
        .post(HOME)
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .header("x-plugin-files", "1")
        .json(json!({ "title": "Lamp" }))
        .await;
    assert_eq!(upload.status().as_u16(), 501);

    let logo = plugin["logo"].as_str().expect("the logo");
    let apps = shown(&world, &world.member, HOME, "installedApps").await;
    assert_eq!(
        apps,
        json!([{ "id": PLUGIN, "name": "Page probe", "logo": logo }])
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
    assert_eq!(status(&world, &world.member, bundle).await, 200);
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

#[test]
#[ignore = "writes the registry that resources/e2e/plugin-page.spec.ts serves"]
fn writes_the_registry_of_the_browser_test() {
    let variable = |name: &str| std::env::var(name).expect("the browser test sets it");
    let directory = std::path::PathBuf::from(variable("ACLOUD_E2E_REGISTRY"));
    let package = directory.join(format!("{PLUGIN}-0.1.0.acpkg"));
    std::fs::copy(variable("ACLOUD_PAGE_PACKAGE"), &package).expect("the built package");
    let signer = SigningKey::from_bytes(&[42; 32]);
    let base = variable("ACLOUD_E2E_REGISTRY_URL");
    let (_, index, _) =
        build_signed_registry_index("Fixtures", &base, &[package], &signer).expect("signed index");
    let signature = sign_bytes(index.as_bytes(), &signer);
    for (name, content) in [
        ("index.json.sig", signature),
        ("index.json", index),
        ("public.key", hex::encode(signer.verifying_key().to_bytes())),
    ] {
        std::fs::write(directory.join(name), content).expect("write the registry");
    }
}
