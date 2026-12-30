use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, confirming, release};
use crate::component_http::world::World;

const PLUGIN: &str = "chain-tail";
const HOST: &str = "tracker.example.org";

fn needing() -> Release {
    let mut release = release(PLUGIN, "1.0.0", Fixture::Tail);
    release.scopes = r#""acloud:platform/servers""#;
    release.sections = "[servers.requests]\nwhy = { en = \"Sends your web requests\" }\n";
    release
}

async fn installed() -> World {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[needing()]);
    world.subscribe(&shelf).await;
    let request = confirming(&world.offer(PLUGIN).await);
    let response = world
        .app
        .post(format!("/store/apps/{PLUGIN}/install"))
        .acting_as(&world.admin)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .json(request)
        .await;
    assert!(response.status().as_u16() < 400, "{}", response.status());
    world
}

async fn enter(world: &World, account: &Account, body: Value) -> u16 {
    world
        .app
        .put(format!("/admin/plugins/{PLUGIN}/component-servers"))
        .acting_as(account)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .json(body)
        .await
        .status()
        .as_u16()
}

async fn entries(world: &World) -> Value {
    let response = world
        .app
        .get(format!("/admin/apps/{PLUGIN}"))
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin")
        .await;
    response.assert_ok();
    let app = response.assert_inertia().prop("app").cloned();
    app.expect("the app of the page")["servers"][0].clone()
}

fn server(need: &str, host: &str) -> Value {
    json!({ "need": need, "host": host, "port": 8443, "inNetwork": true, "ca": null })
}

#[tokio::test]
async fn an_administrator_enters_one_server_and_removes_it_again() {
    let world = installed().await;
    let need = entries(&world).await;
    assert_eq!(need["why"], "Sends your web requests");
    assert_eq!(need["entries"], json!([]));

    for host in ["first.example.org", HOST] {
        assert!(enter(&world, &world.admin, server("requests", host)).await < 400);
    }
    let need = entries(&world).await;
    assert_eq!(need["entries"].as_array().map(Vec::len), Some(1));
    assert_eq!(need["entries"][0]["host"], HOST);
    assert_eq!(need["entries"][0]["port"], 8443);
    assert_eq!(need["entries"][0]["inNetwork"], true);
    assert_eq!(need["entries"][0]["hasOwnAuthority"], false);

    let removed = world
        .app
        .delete(format!("/admin/plugins/{PLUGIN}/component-servers"))
        .acting_as(&world.admin)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .json(json!({ "host": HOST, "port": 8443 }))
        .await;
    assert!(removed.status().as_u16() < 400, "{}", removed.status());
    assert_eq!(entries(&world).await["entries"], json!([]));
}

#[tokio::test]
async fn only_an_administrator_enters_a_server_the_app_asks_for() {
    let world = installed().await;

    assert_eq!(
        enter(&world, &world.member, server("requests", HOST)).await,
        403
    );
    for refused in [server("other", HOST), server("requests", "127.0.0.1")] {
        assert_eq!(
            enter(&world, &world.admin, refused.clone()).await,
            422,
            "{refused}"
        );
    }
    assert_eq!(entries(&world).await["entries"], json!([]));
}

#[tokio::test]
async fn an_entry_shows_where_its_name_leads() {
    let world = installed().await;

    assert!(enter(&world, &world.admin, server("requests", "localhost")).await < 400);
    let entry = entries(&world).await["entries"][0].clone();
    assert_eq!(entry["reach"], "never");
    let addresses = entry["addresses"].as_array().expect("addresses");
    assert!(addresses.contains(&json!("127.0.0.1")), "{addresses:?}");

    assert!(enter(&world, &world.admin, server("requests", "nowhere.invalid")).await < 400);
    let entry = entries(&world).await["entries"][0].clone();
    assert_eq!(entry["reach"], "unresolved");
    assert_eq!(entry["addresses"], json!([]));
}

#[tokio::test]
async fn an_administrator_allows_an_entry_inside_the_network_and_its_authority_stays() {
    let world = installed().await;
    let ca = "-----BEGIN CERTIFICATE-----\nnot read before a connection\n-----END CERTIFICATE-----";
    let refused =
        json!({ "need": "requests", "host": HOST, "port": 8443, "inNetwork": false, "ca": ca });
    assert!(enter(&world, &world.admin, refused).await < 400);
    let allow = |account: Account, host: &str| {
        world
            .app
            .put(format!("/admin/plugins/{PLUGIN}/component-servers/network"))
            .acting_as(&account)
            .with_session(crate::support::confirmed())
            .header("x-acloud-zone", "admin")
            .header("accept", "application/json")
            .json(json!({ "host": host, "port": 8443 }))
    };

    let denied = allow(world.member.clone(), HOST).await;
    assert_eq!(denied.status().as_u16(), 403);
    let unknown = allow(world.admin.clone(), "other.example.org").await;
    assert_eq!(unknown.status().as_u16(), 422);
    assert_eq!(entries(&world).await["entries"][0]["inNetwork"], false);

    let allowed = allow(world.admin.clone(), HOST).await;
    assert!(allowed.status().as_u16() < 400, "{}", allowed.status());
    let entry = entries(&world).await["entries"][0].clone();
    assert_eq!(entry["inNetwork"], true);
    assert_eq!(entry["hasOwnAuthority"], true);
}
