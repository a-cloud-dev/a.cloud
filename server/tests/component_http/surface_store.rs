use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::component_http::surface::{PLUGIN, built_with, installed, take, take_built};
use crate::component_http::world::World;
use crate::support::PASSWORD;

async fn reach_of(world: &World, login: &TestResponse) -> serde_json::Value {
    let request = world.app.post("/device-stores").with_cookies_from(login);
    let answer = request
        .header("x-acloud-zone", "admin")
        .json(json!({ "signIns": [], "apps": [PLUGIN] }))
        .await;
    answer.assert_ok();
    let answer: serde_json::Value = serde_json::from_str(&answer.text()).expect("the answer");
    answer["apps"][PLUGIN].clone()
}

async fn permit(world: &World, digest: &str, granted: bool) {
    let right = json!({
        "plugin": PLUGIN, "digest": digest,
        "capability": "acloud:device-store", "granted": granted,
    });
    let path = "/admin/plugins/components/grants";
    let (code, body) = world.admin_send("PUT", path, right).await;
    assert_eq!(code, 302, "{body}");
}

async fn member(world: &World) -> TestResponse {
    let form = [("login", "component-member"), ("password", PASSWORD)];
    world.app.post("/login").form(form).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_store_on_a_device_needs_its_right() {
    let (world, shelf, first) = installed().await;
    let login = &member(&world).await;
    let open = reach_of(&world, login).await;
    let denied = json!({ "reach": "denied", "installed": open["installed"] });

    permit(&world, &first.digest, false).await;
    assert_eq!(reach_of(&world, login).await, denied);
    let second = take(&world, &shelf, "0.2.0").await;
    assert_eq!(reach_of(&world, login).await, denied);
    permit(&world, &second.digest, true).await;
    assert_eq!(reach_of(&world, login).await, open);

    let undeclared = built_with("0.3.0", "\"acloud:surface\"");
    take_built(&world, &shelf, "0.3.0", undeclared).await;
    assert_eq!(reach_of(&world, login).await, denied);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_store_on_a_device_follows_its_app() {
    let (world, shelf, _first) = installed().await;
    let login = &member(&world).await;
    let open = reach_of(&world, login).await;
    assert_eq!(open["reach"], "open");
    take(&world, &shelf, "0.2.0").await;
    assert_eq!(reach_of(&world, login).await, open);

    let desired = format!("/admin/plugins/{PLUGIN}/component-desired");
    let off = json!({ "enabled": false });
    let (code, body) = world.admin_send("PUT", &desired, off).await;
    assert_eq!(code, 302, "{body}");
    let seen = reach_of(&world, login).await;
    assert_eq!(seen["reach"], "off");
    assert_eq!(seen["installed"], open["installed"]);

    let remove = format!("/admin/apps/{PLUGIN}");
    let (code, body) = world.admin_send("DELETE", &remove, json!({})).await;
    assert_eq!(code, 302, "{body}");
    let gone = json!({ "reach": "gone", "installed": null });
    assert_eq!(reach_of(&world, login).await, gone);
}

async fn active_generation(world: &World) -> i64 {
    let status = world.status().await;
    status["active"]["generation"].as_i64().expect("one")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_store_on_a_device_outlives_a_version_without_the_right() {
    let (world, shelf, _first) = installed().await;
    let login = &member(&world).await;
    let open = reach_of(&world, login).await;
    assert_eq!(open["reach"], "open");
    let denied = json!({ "reach": "denied", "installed": open["installed"] });
    let undeclared = built_with("0.2.0", "\"acloud:surface\"");
    take_built(&world, &shelf, "0.2.0", undeclared).await;
    let without = active_generation(&world).await;
    take(&world, &shelf, "0.3.0").await;
    let with = active_generation(&world).await;
    assert_eq!(reach_of(&world, login).await, open);

    let (code, body) = world.rollback(without).await;
    assert_eq!(code, 302, "{body}");
    assert_eq!(reach_of(&world, login).await, denied);

    let (code, body) = world.rollback(with).await;
    assert_eq!(code, 302, "{body}");
    assert_eq!(reach_of(&world, login).await, open);
}
