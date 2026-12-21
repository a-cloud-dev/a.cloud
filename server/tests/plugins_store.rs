#![expect(dead_code, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;
use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::access::TrustContext;
use acloud_plugins::{InstallOptions, PluginError, PluginManager, build_acpkg, sign_bytes};
use ed25519_dalek::SigningKey;
use laravel::testing::prelude::*;

const ECHO_WAT: &str = r#"
(module
  (memory (export "memory") 1)
  (global $bump (mut i32) (i32.const 1024))
  (data (i32.const 64) "{\"status\":\"pong\"}")
  (func (export "acloud_health") (result i32) (i32.const 1))
  (func (export "acloud_alloc") (param $n i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $bump))
    (global.set $bump (i32.add (local.get $p) (local.get $n)))
    (local.get $p))
  (func (export "acloud_call") (param i32 i32 i32 i32) (result i64)
    (i64.or (i64.shl (i64.const 64) (i64.const 32)) (i64.const 17)))
)
"#;

const LOOP_WAT: &str = r#"
(module
  (memory (export "memory") 1)
  (func (export "acloud_alloc") (param i32) (result i32) (i32.const 64))
  (func (export "acloud_call") (param i32 i32 i32 i32) (result i64)
    (loop $inf (br $inf))
    (i64.const 0))
)
"#;

fn plugin_app() -> Application {
    app::testing::configure()
        .with_envs([("ACLOUD_TRUST_ZONE_HEADER", "true")])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

fn manifest_for(id: &str, min_zone: &str) -> String {
    format!(
        r#"
id = "{id}"
name = "Plugin {id}"
version = "1.0.0"
description = "Integration test plugin"
runtime = "wasm"
entry = "plugin.wasm"
icon = "assets/icon.svg"

[network]
default_min_zone = "{min_zone}"

[capabilities]
scopes = ["files:read"]

[config.instance]
api_token = {{ type = "secret", label = "API Token", required = false }}
base_url = {{ type = "url", label = "Base URL", required = false }}
"#
    )
}

fn build_signed(id: &str, min_zone: &str, wat_src: &str) -> (Vec<u8>, String, String) {
    let signing = SigningKey::from_bytes(&[9_u8; 32]);
    let pub_hex = hex::encode(signing.verifying_key().to_bytes());
    let wasm = wat::parse_str(wat_src).expect("parse wat");
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'/>";
    let pkg = build_acpkg(
        &manifest_for(id, min_zone),
        Some(&wasm),
        &[("assets/icon.svg", svg)],
    )
    .expect("build acpkg");
    let sig_hex = sign_bytes(&pkg, &signing);
    (pkg, pub_hex, sig_hex)
}

async fn assert_secret_config_and_probe(app: &Application, admin: &app::support::Account) {
    let detail: acloud_api::PluginDetailView = serde_json::from_value(
        app.put("/admin/plugins/demo-echo/config")
            .acting_as(admin)
            .header("x-acloud-zone", "admin")
            .json(json!({
                "scopeKind": "instance",
                "scopeId": "",
                "values": {
                    "api_token": "super-secret-value",
                    "base_url": "https://demo.lan"
                },
                "clearSecrets": []
            }))
            .await
            .assert_ok()
            .json(),
    )
    .expect("updated plugin detail");
    assert_eq!(
        detail.config_values.get("base_url").map(String::as_str),
        Some("https://demo.lan")
    );
    assert!(!detail.config_values.contains_key("api_token"));
    let token_field = detail
        .plugin
        .config_fields
        .iter()
        .find(|f| f.key == "api_token")
        .expect("token field");
    assert!(token_field.has_value);

    let probe: acloud_api::PluginTestConnectionResponse = serde_json::from_value(
        app.post("/admin/plugins/demo-echo/test")
            .acting_as(admin)
            .header("x-acloud-zone", "admin")
            .await
            .assert_ok()
            .json(),
    )
    .expect("probe response");
    assert!(probe.ok);
}

#[laravel::test(app = plugin_app)]
async fn invalid_signature_rejected_and_signed_acpkg_runs_with_zone_and_sandbox_csp(
    app: Application,
) {
    let admin = support::member(&app, "admin", true).await;
    let alice = support::member(&app, "alice", false).await;
    let (pkg, pub_hex, sig_hex) = build_signed("demo-echo", "vpn", ECHO_WAT);

    let mut tampered = pkg.clone();
    if let Some(last) = tampered.last_mut() {
        *last ^= 0xff;
    }
    app.post("/admin/store/upload")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .header("x-acloud-public-key", &pub_hex)
        .header("x-acloud-signature", &sig_hex)
        .header("accept", "application/json")
        .body(tampered)
        .await
        .assert_unprocessable();

    let installed: acloud_api::PluginCatalogItemView = serde_json::from_value(
        app.post("/admin/store/upload")
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .header("x-acloud-public-key", &pub_hex)
            .header("x-acloud-signature", &sig_hex)
            .header("accept", "application/json")
            .body(pkg)
            .await
            .assert_ok()
            .json(),
    )
    .expect("installed plugin");
    assert_eq!(installed.id, "demo-echo");

    let ok_action: acloud_api::PluginActionResponse = serde_json::from_value(
        app.post("/plugins/demo-echo/action")
            .acting_as(&alice)
            .header("x-acloud-zone", "vpn")
            .json(json!({ "action": "ping", "payload": {} }))
            .await
            .assert_ok()
            .json(),
    )
    .expect("vpn action");
    assert!(ok_action.ok);
    assert_eq!(ok_action.data, json!({ "status": "pong" }));

    app.post("/plugins/demo-echo/action")
        .acting_as(&alice)
        .header("x-acloud-zone", "public")
        .json(json!({ "action": "ping", "payload": {} }))
        .await
        .assert_forbidden();

    let asset = app
        .get("/plugin-assets/demo-echo/1.0.0/assets/icon.svg")
        .await;
    asset.assert_ok();
    asset.assert_header("cache-control", "public, max-age=31536000, immutable");
    assert_secret_config_and_probe(&app, &admin).await;
}

#[laravel::test(app = plugin_app)]
async fn infinite_loop_wasm_is_killed_by_fuel_limit(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let alice = support::member(&app, "alice", false).await;
    let (pkg, pub_hex, sig_hex) = build_signed("looper", "public", LOOP_WAT);

    app.post("/admin/store/upload")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .header("x-acloud-public-key", &pub_hex)
        .header("x-acloud-signature", &sig_hex)
        .body(pkg)
        .await
        .assert_ok();

    let response = app
        .post("/plugins/looper/action")
        .acting_as(&alice)
        .header("x-acloud-zone", "public")
        .json(json!({ "action": "spin", "payload": {} }))
        .await;
    response.assert_status(504);
}

async fn wait_for_loaded(manager: &PluginManager, plugin_id: &str) -> bool {
    for _ in 0..40 {
        if manager.is_loaded(plugin_id) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

#[laravel::test(app = plugin_app)]
async fn hot_reload_and_capability_guard_work_across_second_instance_via_event_bus(
    app: Application,
) {
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let cache_a = tempfile::tempdir().expect("cache a");
    let cache_b = tempfile::tempdir().expect("cache b");
    let manager_a = PluginManager::new(cloud.clone(), Some(cache_a.path()), BTreeMap::new())
        .expect("manager a");
    let manager_b = PluginManager::new(cloud.clone(), Some(cache_b.path()), BTreeMap::new())
        .expect("manager b");
    manager_b.spawn_hot_reload();
    tokio::time::sleep(Duration::from_millis(150)).await;

    let (pkg, pub_hex, sig_hex) = build_signed("hot-demo", "public", ECHO_WAT);
    manager_a
        .install_acpkg(
            &pkg,
            InstallOptions {
                expected_sha256: None,
                signature: Some((pub_hex, sig_hex)),
                source_registry_id: None,
                installed_by: None,
                granted_scopes: Some(vec!["files:read".to_owned()]),
                min_zone_override: Some("public".to_owned()),
            },
        )
        .await
        .expect("install on manager a");
    assert!(wait_for_loaded(&manager_b, "hot-demo").await);

    let snapshot = cloud.access.snapshot().await.expect("snapshot");
    let trust = TrustContext {
        zone_id: "public".to_owned(),
        zone_label: "Public".to_owned(),
        rank: 0,
        bound_by_container: false,
    };
    let denied = manager_b
        .invoke(
            "hot-demo",
            "ping",
            &json!({}),
            Some("mail:send"),
            &snapshot,
            &trust,
        )
        .await;
    assert!(matches!(denied, Err(PluginError::CapabilityDenied(_))));

    let ok = manager_b
        .invoke(
            "hot-demo",
            "ping",
            &json!({}),
            Some("files:read"),
            &snapshot,
            &trust,
        )
        .await
        .expect("allowed scope on manager b");
    assert_eq!(ok.data, json!({ "status": "pong" }));
}

#[laravel::test(app = plugin_app)]
async fn install_updates_preserve_state_and_reject_invalid_changes(app: Application) {
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let manager = PluginManager::new(cloud.clone(), None, BTreeMap::new()).expect("manager");
    let (pkg, _, _) = build_signed("lifecycle-demo", "public", ECHO_WAT);
    let options = InstallOptions {
        granted_scopes: Some(vec!["files:read".to_owned()]),
        ..InstallOptions::default()
    };
    manager.install_acpkg(&pkg, options).await.expect("install");
    cloud
        .plugins
        .set_enabled("lifecycle-demo", false)
        .await
        .expect("disable");
    let updated = manager
        .install_acpkg(&pkg, InstallOptions::default())
        .await
        .expect("update");
    assert!(!updated.enabled);
    assert_eq!(updated.status, "disabled");
    assert_eq!(
        cloud
            .plugins
            .list_grants("lifecycle-demo")
            .await
            .expect("grants")
            .len(),
        1
    );
    let invalid = InstallOptions {
        granted_scopes: Some(vec!["mail:send".to_owned()]),
        ..InstallOptions::default()
    };
    assert!(manager.install_acpkg(&pkg, invalid).await.is_err());
    let invalid_zone = InstallOptions {
        min_zone_override: Some("missing-zone".to_owned()),
        ..InstallOptions::default()
    };
    assert!(manager.install_acpkg(&pkg, invalid_zone).await.is_err());
    assert_eq!(
        cloud
            .plugins
            .list_grants("lifecycle-demo")
            .await
            .expect("grants")
            .len(),
        1
    );
    let empty = InstallOptions {
        granted_scopes: Some(Vec::new()),
        ..InstallOptions::default()
    };
    manager
        .install_acpkg(&pkg, empty)
        .await
        .expect("clear grants");
    assert!(
        cloud
            .plugins
            .list_grants("lifecycle-demo")
            .await
            .expect("grants")
            .is_empty()
    );
}
