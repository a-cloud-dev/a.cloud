use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::store_drive::{PLUGIN, gallery};
use crate::component_http::store_world::Shelf;
use crate::component_http::world::World;

async fn reading_world() -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    let mut release = gallery();
    release.sections = "[[reads_all]]\nkinds = [\"application/pdf\"]\n\
        why = { en = \"Shows your documents\", de = \"Zeigt deine Dokumente\" }\n";
    shelf.publish(&[release]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    (world, shelf)
}

fn address() -> String {
    format!("/account/app-files/{PLUGIN}/reading")
}

async fn seen(world: &World) -> Value {
    let response = world
        .app
        .get(address())
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .await;
    response.assert_status(200);
    serde_json::from_str(&response.text()).expect("json")
}

async fn answer(world: &World, allow: bool, site: &str) -> (u16, Value) {
    let response = world
        .app
        .put(address())
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .header("sec-fetch-site", site)
        .json(json!({ "allow": allow, "kinds": ["application/pdf"], "withShared": false }))
        .await;
    let body = serde_json::from_str(&response.text()).unwrap_or(Value::Null);
    (response.status().as_u16(), body)
}

async fn switch(world: &World, allowed: bool) -> u16 {
    let path = format!("/admin/apps/{PLUGIN}/reading");
    let (status, _) = world
        .admin_send("PUT", &path, json!({ "allowed": allowed }))
        .await;
    status
}

#[tokio::test]
async fn a_person_agrees_and_takes_it_back_on_files_in_apps() {
    let (world, _shelf) = reading_world().await;
    assert_eq!(seen(&world).await["state"], "notAsked");
    assert_eq!(seen(&world).await["why"], "Shows your documents");

    let (refused, _) = answer(&world, true, "cross-site").await;
    assert_eq!(refused, 403);

    let (status, body) = answer(&world, true, "same-origin").await;
    assert_eq!((status, body["leftAgents"].as_i64()), (200, Some(0)));
    assert_eq!(seen(&world).await["state"], "given");
    let exported = world
        .app
        .get("/account/export.zip")
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    assert_eq!(exported.status().as_u16(), 200);

    let taken = world
        .app
        .delete(address())
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    assert!(taken.status().is_redirection(), "{}", taken.status());
    assert_eq!(seen(&world).await["state"], "notAsked");
}

#[tokio::test]
async fn the_administrator_switches_it_off_for_everybody_and_agreements_are_forgotten() {
    let (world, _shelf) = reading_world().await;
    answer(&world, true, "same-origin").await;

    assert_eq!(switch(&world, false).await, 302);

    assert_eq!(seen(&world).await["state"], "switchedOff");
    let (status, _) = answer(&world, true, "same-origin").await;
    assert_eq!(status, 403);

    assert_eq!(switch(&world, true).await, 302);
    assert_eq!(seen(&world).await["state"], "notAsked");
}

#[tokio::test]
async fn an_app_installed_again_has_to_ask_again() {
    let (world, _shelf) = reading_world().await;
    answer(&world, true, "same-origin").await;
    let app = format!("/admin/apps/{PLUGIN}");
    let enabled = format!("{app}/enabled");

    let (off, _) = world
        .admin_send("PUT", &enabled, json!({ "enabled": false }))
        .await;
    let (removed, _) = world.admin_send("DELETE", &app, json!({})).await;
    world.take_offer(PLUGIN).await;

    assert_eq!((off, removed), (302, 302));
    assert_eq!(seen(&world).await["state"], "notAsked");
}
