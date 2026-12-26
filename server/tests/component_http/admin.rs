use acloud_core::Cloud;
use acloud_core::capabilities::FREE_INTERFACES;
use acloud_core::plugins;
use acloud_rights::{KNOWN_CAPABILITIES, SERVICE_IDENTITY_CAPABILITY};
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::component_http::fixtures::Fixture;
use crate::component_http::world::{
    self, Digests, FRONT, MIDDLE, MIDDLE_INTERFACE, TAIL, TAIL_INTERFACE, World,
};

const ASKS: &str = "[capabilities]\nscopes = [\"acloud:platform/config\", \"vendor:unheard\"]\nhttp = [\"api.example.test\"]\n";
const GRANTS: &str = "/admin/plugins/components/grants";

fn selection(digests: &Digests) -> String {
    format!(
        "{FRONT}:{},{MIDDLE}:{},{TAIL}:{}",
        digests.front, digests.middle, digests.tail
    )
}

fn source_is_trusted(engine: &Value, registry: &str) -> bool {
    engine["sources"]
        .as_array()
        .expect("sources")
        .iter()
        .any(|source| source["registry"] == registry && source["trusted"] == true)
}

fn of<'a>(list: &'a Value, plugin: &str) -> &'a Value {
    list.as_array()
        .expect("a list")
        .iter()
        .find(|item| item["plugin"] == plugin)
        .expect("the plugin")
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_lists_versions_sources_and_requests_by_their_raw_names() {
    let world = World::new().await;
    let digest = world
        .install_asking(TAIL, "1.0.0", Fixture::Tail, ASKS)
        .await;

    let engine = world.engine(&world.app, "").await;

    let version = of(&engine["versions"], TAIL);
    assert_eq!(version["digest"], digest);
    assert_eq!(version["version"], "1.0.0");
    assert_eq!(version["source"], format!("{TAIL}-1.0.0-registry"));
    assert_eq!(version["trusted"], true);
    assert_eq!(version["enabled"], true);
    assert_eq!(version["exports"], json!([TAIL_INTERFACE]));
    assert_eq!(
        version["requests"],
        json!([
            {"capability": "acloud:platform/config", "resource": null, "supported": true},
            {"capability": "vendor:unheard", "resource": null, "supported": false},
            {"capability": "http", "resource": "api.example.test", "supported": true},
        ])
    );
    assert!(source_is_trusted(
        &engine,
        &format!("{TAIL}-1.0.0-registry")
    ));
    assert!(engine["review"].is_null());
    assert!(engine["runtime"]["active"].is_null());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_review_names_missing_bindings_before_anything_changes() {
    let (world, digests) = World::installed().await;

    let engine = world.engine(&world.app, &selection(&digests)).await;

    let review = &engine["review"];
    assert!(review["plan"].is_null(), "{review}");
    assert!(review["problem"].is_string(), "{review}");
    let binding = &review["bindings"][0];
    assert_eq!(binding["consumer"], FRONT);
    assert_eq!(binding["interface"], MIDDLE_INTERFACE);
    assert_eq!(binding["required"], true);
    assert_eq!(binding["providers"][0]["plugin"], MIDDLE);
    assert_eq!(binding["providers"][0]["approved"], false);

    world.approve_chain(&digests).await;
    let engine = world.engine(&world.app, &selection(&digests)).await;

    let review = &engine["review"];
    assert!(review["problem"].is_null(), "{review}");
    assert_eq!(review["plan"]["edges"].as_array().map(Vec::len), Some(2));
    assert_eq!(review["bindings"][0]["providers"][0]["approved"], true);
    assert_eq!(engine["approvals"].as_array().map(Vec::len), Some(2));
    assert!(engine["runtime"]["active"].is_null());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_malformed_selection_is_refused() {
    let world = World::new().await;

    let response = world
        .app
        .get("/admin/store?select=nonsense")
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .await;

    assert_eq!(response.status().as_u16(), 422, "{}", response.text());
}

#[tokio::test(flavor = "multi_thread")]
async fn grants_are_stored_listed_and_revoked_only_for_declared_capabilities() {
    let world = World::new().await;
    let digest = world
        .install_asking(TAIL, "1.0.0", Fixture::Tail, ASKS)
        .await;
    let grant = |capability: &str, resource: Option<&str>, granted: bool| {
        json!({
            "plugin": TAIL, "digest": digest, "capability": capability,
            "resource": resource, "granted": granted,
        })
    };

    let (status, text) = world
        .admin_send("PUT", GRANTS, grant("vendor:unheard", None, true))
        .await;
    assert_eq!(status, 422, "{text}");
    assert!(
        text.contains("does not support the permission vendor:unheard"),
        "{text}"
    );

    for body in [
        grant("acloud:platform/config", None, true),
        grant("http", Some("api.example.test"), true),
    ] {
        let (status, text) = world.admin_send("PUT", GRANTS, body).await;
        assert_eq!(status, 302, "{text}");
    }
    let (status, text) = world
        .admin_send("PUT", GRANTS, grant("acloud:platform/sql", None, true))
        .await;
    assert_eq!(status, 422, "{text}");
    let engine = world.engine(&world.app, "").await;
    assert_eq!(
        engine["grants"],
        json!([
            {"plugin": TAIL, "capability": "acloud:platform/config", "resource": null, "supported": true},
            {"plugin": TAIL, "capability": "http", "resource": "api.example.test", "supported": true},
        ])
    );

    let (status, text) = world
        .admin_send("PUT", GRANTS, grant("acloud:platform/config", None, false))
        .await;
    assert_eq!(status, 302, "{text}");
    let engine = world.engine(&world.app, "").await;
    assert_eq!(engine["grants"].as_array().map(Vec::len), Some(1));
}

#[tokio::test(flavor = "multi_thread")]
async fn history_keeps_earlier_generations_and_a_refusal_says_why() {
    let (world, digests) = World::serving().await;

    let (status, body) = world
        .admin_send(
            "POST",
            "/admin/plugins/components/rollback",
            json!({"generation": 9, "expectedRevision": world.revision().await}),
        )
        .await;
    assert_eq!(status, 422, "{body}");
    assert!(body.contains("not retained"), "{body}");

    let (status, body) = world.activate(&digests).await;
    assert_eq!(status, 302, "{body}");
    let engine = world.engine(&world.app, "").await;
    let numbers: Vec<&Value> = engine["history"]
        .as_array()
        .expect("history")
        .iter()
        .map(|entry| &entry["generation"])
        .collect();
    assert_eq!(numbers, [&json!(2), &json!(1)]);
    assert_eq!(
        engine["history"][0]["order"].as_array().map(Vec::len),
        Some(3)
    );
    assert!(
        engine["history"][0]["createdAt"]
            .as_i64()
            .is_some_and(|at| at > 0)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_immediate_cutover_is_accepted_and_an_unknown_one_refused() {
    let (world, digests) = World::serving().await;
    let body = |cutover: &str, revision: i64| {
        json!({
            "artifacts": world::artifacts(&digests),
            "expectedRevision": revision,
            "cutover": cutover,
        })
    };

    let (status, text) = world
        .admin_send(
            "POST",
            "/admin/plugins/components/activate",
            body("sideways", world.revision().await),
        )
        .await;
    assert_eq!(status, 422, "{text}");
    let (status, text) = world
        .admin_send(
            "POST",
            "/admin/plugins/components/activate",
            body("revoke", world.revision().await),
        )
        .await;
    assert_eq!(status, 302, "{text}");
}

#[tokio::test(flavor = "multi_thread")]
async fn distrusting_a_source_is_shown_and_takes_effect() {
    let (world, _) = World::serving().await;
    let registry = format!("{TAIL}-1.0.0-registry");

    let (status, body) = world
        .admin_send(
            "PUT",
            &format!("/admin/store/registries/{registry}/component-trust"),
            json!({"trusted": false}),
        )
        .await;

    assert_eq!(status, 302, "{body}");
    let engine = world.engine(&world.app, "").await;
    assert_eq!(of(&engine["versions"], TAIL)["trusted"], false);
    assert!(matches!(world.call("lamp").await.0, 403 | 503));
}

fn every_action(digests: &Digests) -> [(&'static str, String, Value); 6] {
    let registry = format!("/admin/store/registries/{TAIL}-1.0.0-registry/component-trust");
    let desired = format!("/admin/plugins/{TAIL}/component-desired");
    [
        ("PUT", registry, json!({"trusted": false})),
        ("PUT", desired, json!({"enabled": false})),
        (
            "PUT",
            "/admin/plugins/components/approvals".into(),
            json!({
                "consumer": FRONT, "consumerDigest": digests.front, "interface": MIDDLE_INTERFACE,
                "provider": MIDDLE, "providerDigest": digests.middle, "approved": true,
            }),
        ),
        (
            "PUT",
            GRANTS.into(),
            json!({"plugin": TAIL, "digest": digests.tail, "capability": "x", "granted": true}),
        ),
        (
            "POST",
            "/admin/plugins/components/activate".into(),
            json!({"artifacts": world::artifacts(digests), "expectedRevision": 0}),
        ),
        (
            "POST",
            "/admin/plugins/components/rollback".into(),
            json!({"generation": 1, "expectedRevision": 0}),
        ),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn only_administrators_reach_the_page_and_every_action() {
    let (world, digests) = World::installed().await;
    for (method, path, body) in every_action(&digests) {
        let request = match method {
            "PUT" => world.app.put(&path),
            _ => world.app.post(&path),
        };
        let response = request
            .acting_as(&world.member)
            .header("accept", "application/json")
            .json(body)
            .await;
        assert_eq!(response.status().as_u16(), 403, "{method} {path}");
    }
    let page = world
        .app
        .get("/admin/store")
        .acting_as(&world.member)
        .header("accept", "application/json")
        .await;
    assert_eq!(page.status().as_u16(), 403);
    let engine = world.engine(&world.app, "").await;
    assert_eq!(engine["approvals"], json!([]));
    assert_eq!(of(&engine["versions"], TAIL)["enabled"], true);
    assert!(source_is_trusted(
        &engine,
        &format!("{TAIL}-1.0.0-registry")
    ));
    let cloud = world.app.resolve::<Cloud>().await;
    let active = plugins::standing(&mut *cloud.connection().await.expect("active"), "default")
        .await
        .expect("active")
        .active;
    assert_eq!(active, None);
}

#[test]
fn the_engine_tab_describes_every_known_capability() {
    let page = include_str!("../../resources/js/features/plugins/engine/engine.ts");
    for capability in KNOWN_CAPABILITIES {
        let is_described = capability == SERVICE_IDENTITY_CAPABILITY
            || page.contains(&format!("['{capability}', "));
        assert!(is_described, "{capability} has no description");
    }
    assert!(page.contains("['service-identity', "));
}

#[test]
fn every_platform_interface_can_be_granted_or_is_free() {
    for (name, _) in acloud_platform::WIT {
        let interface = format!("acloud:platform/{name}");
        let is_offered = FREE_INTERFACES.contains(&interface.as_str())
            || KNOWN_CAPABILITIES.contains(&interface.as_str());
        assert!(is_offered, "{interface} cannot be installed");
    }
}
