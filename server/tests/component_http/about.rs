use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::chain::restrict;
use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

const PAGE: &str = r#"{"name":"Page","icon":"folder","nav":[]}"#;
const TEXTS: &str = "Open source software in gallery";

fn with_page(id: &'static str, fixture: Fixture) -> Release {
    let mut app = release(id, "1.0.0", fixture);
    app.assets.push(("page/page.js", b"export {}".to_vec()));
    app.assets.push(("page/page.json", PAGE.into()));
    app
}

async fn installed() -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    let mut gallery = with_page("gallery", Fixture::CountedGallery);
    gallery.scopes = r#""acloud:platform/authorization", "acloud:platform/live",
        "acloud:platform/notifications""#;
    gallery.sections = "[notifications.announced]\nen = \"News\"\n\
        [[resources]]\nkind = \"room\"\nactions = [\"share\", \"read\"]\nto_see = \"read\"\n";
    gallery
        .assets
        .push(("THIRD-PARTY-LICENCES.txt", TEXTS.into()));
    shelf.publish(&[gallery, with_page("today", Fixture::Today)]);
    world.subscribe(&shelf).await;
    world.take_offer("gallery").await;
    world.take_offer("today").await;
    (world, shelf)
}

async fn listed(world: &World, zone: &str) -> Value {
    let page = world
        .app
        .get("/about")
        .acting_as(&world.member)
        .header("x-acloud-zone", zone)
        .await;
    page.assert_ok()
        .assert_inertia()
        .prop("about.apps")
        .expect("the apps")
        .clone()
}

async fn read(world: &World, address: &str, zone: &str) -> (u16, String) {
    let answer = world
        .app
        .get(address)
        .acting_as(&world.member)
        .header("x-acloud-zone", zone)
        .await;
    (answer.status().as_u16(), answer.text())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_person_reads_the_licences_of_the_apps_they_may_open() {
    let (world, _shelf) = installed().await;

    let apps = listed(&world, "public").await;

    let address = apps[0]["href"].as_str().expect("an address").to_owned();
    assert!(address.starts_with("/about/licences/gallery/"), "{address}");
    assert_eq!(apps, json!([{ "name": "Page", "href": address }]));
    let served = world.app.get(&address).acting_as(&world.member).await;
    served
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=utf-8")
        .assert_header("x-content-type-options", "nosniff");
    assert_eq!(served.text(), TEXTS);
    let forged = format!("/about/licences/gallery/{}", "0".repeat(64));
    assert_eq!(read(&world, &forged, "public").await.0, 404);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn the_licences_of_a_closed_app_are_neither_listed_nor_served() {
    let (world, _shelf) = installed().await;
    let address = listed(&world, "public").await[0]["href"]
        .as_str()
        .expect("an address")
        .to_owned();

    let guest = world.app.get(&address).await;
    assert!(!guest.status().is_success(), "{}", guest.status());
    let about = world.app.get("/about").await;
    about.assert_inertia().equals("about.apps", json!([]));

    restrict(&world, "gallery").await;

    assert_eq!(listed(&world, "public").await, json!([]));
    assert_eq!(read(&world, &address, "public").await.0, 404);
    assert_eq!(read(&world, &address, "admin").await.1, TEXTS);
}
