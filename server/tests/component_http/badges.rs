use laravel::testing::prelude::*;
use serde_json::json;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

pub(super) fn gallery(version: &'static str, name: &str) -> Release {
    let page = json!({ "name": name, "icon": "folder", "nav": [] });
    let mut gallery = release("gallery", version, Fixture::CountedGallery);
    gallery.scopes = r#""acloud:platform/authorization", "acloud:platform/live",
        "acloud:platform/notifications""#;
    gallery.sections = "[notifications.announced]\nen = \"News\"\n\
        [[resources]]\nkind = \"room\"\nactions = [\"share\", \"read\"]\nto_see = \"read\"\n";
    gallery.assets.push(("page/page.js", b"export {}".to_vec()));
    gallery
        .assets
        .push(("page/page.json", page.to_string().into()));
    gallery
}

pub(super) async fn installed() -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[gallery("1.0.0", "Gallery")]);
    world.subscribe(&shelf).await;
    world.take_offer("gallery").await;
    (world, shelf)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_app_shows_its_number_to_who_may_open_it() {
    let (world, _shelf) = installed().await;

    let home = world
        .app
        .get("/home")
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    let first = home.assert_inertia();
    assert!(first.prop("badges").is_none(), "asked after the page opens");
    let loaded = first.load_deferred_props().await;

    assert_eq!(loaded.prop("badges"), Some(&json!({ "gallery": 3 })));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_reload_for_one_app_asks_no_other() {
    let (world, _shelf) = installed().await;

    let home = world
        .app
        .get("/home")
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("x-acloud-badge", "another")
        .await;
    let loaded = home.assert_inertia().load_deferred_props().await;

    assert_eq!(loaded.prop("badges"), Some(&json!({})));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_page_before_sign_in_leaves_no_numbers_behind() {
    let (world, _shelf) = installed().await;

    let login = world.app.get("/login").await;
    let loaded = login.assert_inertia().load_deferred_props().await;

    assert_eq!(loaded.prop("badges"), None);
}
