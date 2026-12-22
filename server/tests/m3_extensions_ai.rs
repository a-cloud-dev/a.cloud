#![expect(dead_code, clippy::expect_used)]

mod support;
#[path = "support/trust.rs"]
mod trust;

use acloud_core::Cloud;
use acloud_core::access::{ExposurePolicy, OutsideUi, TargetKind};
use acloud_core::plugins::NewEntityLink;
use acloud_plugins::sdk::{generate_keypair_hex, parse_signing_key};
use acloud_plugins::{InstallOptions, PluginManager, build_acpkg, sign_bytes};
use laravel::testing::prelude::*;
use serde_json::json;

const ECHO_WAT: &str = r#"
(module
  (memory (export "memory") 1)
  (global $bump (mut i32) (i32.const 1024))
  (data (i32.const 64) "{\"ok\":true,\"blocks\":[]}")
  (func (export "acloud_health") (result i32) (i32.const 1))
  (func (export "acloud_alloc") (param $n i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $bump))
    (global.set $bump (i32.add (local.get $p) (local.get $n)))
    (local.get $p))
  (func (export "acloud_call") (param i32 i32 i32 i32) (result i64)
    (i64.or (i64.shl (i64.const 64) (i64.const 32)) (i64.const 23)))
)
"#;

fn test_app() -> Application {
    app::testing::configure()
        .with_envs([("ACLOUD_TRUST_ZONE_HEADER", "true")])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

fn manifest_with_slots_and_tools(id: &str, min_zone: &str) -> String {
    format!(
        r#"
id = "{id}"
name = "Suite {id}"
version = "1.2.0"
description = "M3 integration plugin"
runtime = "wasm"
entry = "plugin.wasm"

[network]
default_min_zone = "{min_zone}"

[capabilities]
scopes = ["files:read", "ai:tools"]

[[contributes.slots]]
id = "inspector-card"
target = "files.inspector"
mode = "declarative"
entry = "inspect"
title = "OCR Details"

[[contributes.ai_tools]]
name = "find_invoice"
description = "Find invoices in Paperless"
write = false
"#
    )
}

async fn save_policy(cloud: &Cloud, policy: ExposurePolicy) {
    let snapshot = cloud.access.snapshot().await.expect("snapshot");
    let mut policies: Vec<ExposurePolicy> = snapshot.policies.values().cloned().collect();
    policies.retain(|p| !(p.target_kind == policy.target_kind && p.target_id == policy.target_id));
    policies.push(policy);
    cloud
        .access
        .save_policies(&policies)
        .await
        .expect("policies");
}

async fn seed_paperless(app: &Application) {
    let cloud = app.resolve::<Cloud>().await;
    let manager = app.resolve::<PluginManager>().await;
    let wasm = wat::parse_str(ECHO_WAT).expect("wat");
    let pkg = build_acpkg(
        &manifest_with_slots_and_tools("paperless", "vpn"),
        Some(&wasm),
        &[],
    )
    .expect("pkg");
    let (secret, public_key) = generate_keypair_hex().expect("generate signing key");
    let signature = sign_bytes(&pkg, &parse_signing_key(&secret).expect("signing key"));
    trust::trust_plugin_key(app, &public_key).await;
    manager
        .install_acpkg(&pkg, &signature, InstallOptions::default())
        .await
        .expect("install");
    save_policy(
        &cloud,
        ExposurePolicy {
            target_kind: TargetKind::Plugin,
            target_id: "paperless".to_owned(),
            min_zone_id: "vpn".to_owned(),
            outside_ui: OutsideUi::Lock,
            mask_metadata: true,
            allow_cross_zone_write_only: false,
        },
    )
    .await;
    seed_paperless_data(&cloud).await;
}

async fn seed_paperless_data(cloud: &Cloud) {
    cloud
        .plugins
        .upsert_entity_link(&NewEntityLink {
            plugin_id: "paperless".to_owned(),
            target_kind: "issue".to_owned(),
            target_id: "PRJ-42".to_owned(),
            external_kind: "invoice".to_owned(),
            external_id: "INV-900".to_owned(),
            title: "Secret Q4 Invoice".to_owned(),
            status: "Paid".to_owned(),
            tone: "success".to_owned(),
            url: Some("https://paperless.internal/900".to_owned()),
            meta_json: json!({"amount": 4200}),
        })
        .await
        .expect("link");
    cloud
        .plugins
        .upsert_mount(
            "paperless",
            None,
            "inbox",
            "Paperless Inbox",
            "folder",
            &json!({}),
        )
        .await
        .expect("mount");
    cloud
        .search
        .upsert_plugin_doc(
            "paperless",
            900,
            "SecretInvoice900",
            "docs/900",
            None,
            "Confidential invoice body SecretInvoice900",
        )
        .await
        .expect("index plugin doc");
}

async fn assert_slots_and_links(app: &Application, admin: &app::support::Account) {
    let slots_vpn = app
        .get("/plugins/slots?target=files.inspector")
        .acting_as(admin)
        .header("x-acloud-zone", "vpn")
        .await
        .assert_ok()
        .json();
    assert_eq!(slots_vpn["slots"][0]["pluginId"], "paperless");
    assert_eq!(slots_vpn["slots"][0]["access"]["state"], "available");

    let slots_pub = app
        .get("/plugins/slots?target=files.inspector")
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .await
        .assert_ok()
        .json();
    assert_eq!(slots_pub["slots"][0]["access"]["state"], "zoneRestricted");

    let links_vpn = app
        .get("/plugins/links?targetKind=issue&targetIds=PRJ-42")
        .acting_as(admin)
        .header("x-acloud-zone", "vpn")
        .await
        .assert_ok()
        .json();
    assert_eq!(links_vpn["links"][0]["title"], "Secret Q4 Invoice");

    let links_pub = app
        .get("/plugins/links?targetKind=issue&targetIds=PRJ-42")
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .await
        .assert_ok()
        .json();
    assert_eq!(links_pub["links"][0]["access"]["state"], "zoneRestricted");
    assert_eq!(links_pub["links"][0]["title"], "");
    assert!(links_pub["links"][0]["url"].is_null());
}

async fn assert_mounts_and_search(app: &Application, admin: &app::support::Account) {
    let mounts_vpn = app
        .get("/files/mounts")
        .acting_as(admin)
        .header("x-acloud-zone", "vpn")
        .await
        .assert_ok()
        .json();
    assert_eq!(mounts_vpn["mounts"][0]["mountKey"], "inbox");

    let search_vpn = app
        .get("/search/full?q=SecretInvoice900")
        .acting_as(admin)
        .header("x-acloud-zone", "vpn")
        .await
        .assert_ok()
        .json();
    let vpn_groups = search_vpn["groups"].as_array().cloned().unwrap_or_default();
    assert!(vpn_groups.iter().any(|g| g["kind"] == "plugin"));

    let search_pub = app
        .get("/search/full?q=SecretInvoice900")
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .await
        .assert_ok()
        .json();
    let pub_groups = search_pub["groups"].as_array().cloned().unwrap_or_default();
    assert!(!pub_groups.iter().any(|g| g["kind"] == "plugin"));
}

#[laravel::test(app = test_app)]
async fn slots_entity_links_mounts_and_plugin_search_enforce_network_zones(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    seed_paperless(&app).await;
    assert_slots_and_links(&app, &admin).await;
    assert_mounts_and_search(&app, &admin).await;
}

#[laravel::test(app = test_app)]
async fn ai_block_export_creates_real_drive_csv_and_respects_zone_policy(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let cloud = app.resolve::<Cloud>().await;
    cloud
        .settings
        .set(
            "ai.settings",
            &json!({
                "enabled": true,
                "provider": "ollama",
                "endpoint": "http://127.0.0.1:11434",
                "model": "qwen2.5",
                "confirmation": "write_only",
                "disabledApps": [],
                "allowExternalMcp": false,
                "maxSteps": 4
            })
            .to_string(),
        )
        .await
        .expect("enable ai");

    let payload = json!({
        "action": "export_drive_csv",
        "blockKind": "visual",
        "payload": {
            "title": "Q4 Umsatz",
            "columns": ["Monat", "Umsatz"],
            "rows": [["Okt", "12000"], ["Nov", "15400"]]
        }
    });
    let body = app
        .post("/ai/block/action")
        .acting_as(&admin)
        .header("x-acloud-zone", "vpn")
        .json(payload.clone())
        .await
        .assert_ok()
        .json();
    assert_eq!(body["ok"], true);
    assert!(body["data"]["fileId"].as_i64().unwrap_or(0) > 0);
    assert_eq!(body["data"]["name"], "Q4 Umsatz.csv");

    save_policy(
        &cloud,
        ExposurePolicy {
            target_kind: TargetKind::App,
            target_id: "files".to_owned(),
            min_zone_id: "vpn".to_owned(),
            outside_ui: OutsideUi::Lock,
            mask_metadata: false,
            allow_cross_zone_write_only: false,
        },
    )
    .await;

    app.post("/ai/block/action")
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(payload)
        .await
        .assert_status(400);
}
