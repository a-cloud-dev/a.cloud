use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::badges::installed;
use crate::component_http::world::World;

struct Client {
    version: String,
    held: Vec<String>,
}

async fn first_visit(world: &World, account: &Account) -> (Client, Value) {
    let response = world
        .app
        .get("/home")
        .acting_as(account)
        .header("x-acloud-zone", "public")
        .await;
    let loaded = response.assert_inertia();
    let page = loaded.page();
    let client = Client {
        version: page.version.clone(),
        held: page.metadata.once_props.keys().cloned().collect(),
    };
    (client, Value::Object(page.props.clone()))
}

async fn next_visit(world: &World, account: &Account, client: &Client) -> Value {
    let response = world
        .app
        .get("/home")
        .acting_as(account)
        .header("x-acloud-zone", "public")
        .header("x-inertia", "true")
        .header("x-inertia-version", client.version.as_str())
        .header("x-inertia-except-once-props", client.held.join(","))
        .await;
    response.assert_ok();
    Value::Object(response.assert_inertia().page().props.clone())
}

fn apps(props: &Value) -> Vec<&str> {
    let listed = props["installedApps"].as_array().into_iter().flatten();
    listed.filter_map(|app| app["id"].as_str()).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn what_a_browser_keeps_is_not_sent_again_and_access_is() {
    let (world, _shelf) = installed().await;
    let (client, first) = first_visit(&world, &world.member).await;
    assert_eq!(apps(&first), ["gallery"]);

    let again = next_visit(&world, &world.member, &client).await;

    for kept in ["instance", "installedApps", "preferences"] {
        assert_eq!(again.get(kept), None, "{kept} is kept by the browser");
    }
    assert_eq!(again["access"], first["access"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_renamed_instance_shows_on_the_next_visit() {
    let (world, _shelf) = installed().await;
    let (client, _) = first_visit(&world, &world.member).await;
    let settings = json!({
        "name": "Harbour Cloud", "language": "en", "startPage": "home",
        "linksEnabled": true, "linkExpiryDays": 0, "linkPasswordRequired": false,
            "nextcloudClients": true
    });
    let (status, body) = world.admin_send("PUT", "/admin/settings", settings).await;
    assert_eq!(status, 302, "{body}");

    let again = next_visit(&world, &world.member, &client).await;

    assert_eq!(again["instance"]["name"], "Harbour Cloud");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_app_switched_off_leaves_the_list_on_the_next_visit() {
    let (world, _shelf) = installed().await;
    let (client, _) = first_visit(&world, &world.member).await;
    let (status, body) = world
        .admin_send(
            "PUT",
            "/admin/apps/gallery/enabled",
            json!({ "enabled": false }),
        )
        .await;
    assert_eq!(status, 302, "{body}");

    let again = next_visit(&world, &world.member, &client).await;

    assert_eq!(again.get("installedApps"), Some(&json!([])));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_right_taken_away_shows_on_the_next_visit() {
    let (world, _shelf) = installed().await;
    let (client, _) = first_visit(&world, &world.member).await;
    let zones = json!({ "zones": [
        { "id": "public", "label": "Public", "rank": 0, "cidrs": [], "proxyHeaderValue": "public" },
        { "id": "admin", "label": "Admin", "rank": 20, "cidrs": ["10.9.0.0/24"], "proxyHeaderValue": "admin" }
    ] });
    let (status, body) = world.admin_send("PUT", "/admin/network/zones", zones).await;
    assert_eq!(status, 302, "{body}");
    let policies = json!({ "policies": [{
        "targetKind": "app", "targetId": "gallery", "minZoneId": "admin", "outsideUi": "hide",
        "maskMetadata": true, "allowCrossZoneWriteOnly": false
    }] });
    let (status, body) = world
        .admin_send("PUT", "/admin/network/policies", policies)
        .await;
    assert_eq!(status, 302, "{body}");

    let again = next_visit(&world, &world.member, &client).await;

    assert_eq!(again.get("installedApps"), Some(&json!([])));
}
