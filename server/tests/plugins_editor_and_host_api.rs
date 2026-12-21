#![expect(dead_code, clippy::expect_used)]

mod support;

use acloud_core::Cloud;
use acloud_plugins::sdk::{generate_keypair_hex, parse_signing_key};
use acloud_plugins::{build_acpkg, sign_bytes};
use app::support::Account;
use laravel::testing::prelude::*;

const KV_EDITOR_WAT: &str = r#"
(module
  (import "env" "acloud_host_call" (func $host_call (param i32 i32 i32 i32) (result i64)))
  (memory (export "memory") 2)
  (global $bump (mut i32) (i32.const 4096))
  (data (i32.const 64) "kv.set")
  (data (i32.const 96) "{\"namespace\":\"editor\",\"key\":\"last_ping\",\"value\":{\"engine\":\"markdown-pro\",\"ready\":true}}")
  (func (export "acloud_health") (result i32)
    (i32.const 1))
  (func (export "acloud_alloc") (param $n i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $bump))
    (global.set $bump (i32.add (local.get $p) (local.get $n)))
    (local.get $p))
  (func (export "acloud_call") (param i32 i32 i32 i32) (result i64)
    (call $host_call (i32.const 64) (i32.const 6) (i32.const 96) (i32.const 87)))
)
"#;

const EDITOR_MANIFEST: &str = r#"
id = "markdown-pro"
name = "Markdown Pro"
version = "1.0.0"
description = "Test markdown editor plugin"
runtime = "wasm"
entry = "plugin.wasm"
icon = "assets/icon.svg"

[network]
default_min_zone = "public"

[capabilities]
scopes = ["storage:kv", "files:read", "files:write"]

[[contributes.editors]]
id = "markdown"
title = "Markdown Pro"
extensions = [".md", ".markdown"]
mime_types = ["text/markdown"]
mode = "canvas"
entry = "assets/editor.html"
capabilities = ["view", "edit"]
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

async fn install_markdown_editor_plugin(app: &Application, admin: &Account) {
    let (priv_hex, pub_hex) = generate_keypair_hex();
    let signing_key = parse_signing_key(&priv_hex).expect("parse signing key");
    let wasm = wat::parse_str(KV_EDITOR_WAT).expect("compile wat");
    let pkg = build_acpkg(
        EDITOR_MANIFEST,
        Some(&wasm),
        &[
            ("assets/icon.svg", b"<svg/>"),
            ("assets/editor.html", b"<!doctype html><html></html>"),
        ],
    )
    .expect("build acpkg");
    let sig_hex = sign_bytes(&pkg, &signing_key);

    app.post("/admin/store/upload")
        .acting_as(admin)
        .header("x-acloud-zone", "admin")
        .header("x-acloud-public-key", &pub_hex)
        .header("x-acloud-signature", &sig_hex)
        .header(
            "x-acloud-granted-scopes",
            r#"["storage:kv","files:read","files:write"]"#,
        )
        .body(pkg)
        .await
        .assert_ok();
}

async fn create_markdown_file(app: &Application, admin: &Account, cloud: &Cloud) -> (i64, String) {
    let root = cloud.files.root(admin.user.id).await.expect("root folder");
    let uploaded = app
        .put(format!("/files?parentId={}&name=notes.md", root.node.id))
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .header("content-type", "text/markdown")
        .header("accept", "application/json")
        .body(b"# Hello\n".to_vec())
        .await;
    uploaded.assert_created();
    let created: serde_json::Value = uploaded.json();
    let file_id = created["id"].as_i64().expect("file id");
    let etag = created["etag"].as_str().expect("etag").to_owned();
    (file_id, etag)
}

async fn assert_editor_roundtrip(
    app: &Application,
    admin: &Account,
    file_id: i64,
    initial_etag: &str,
) {
    app.get(format!("/files/{file_id}/edit/markdown-pro"))
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .await
        .assert_ok()
        .assert_inertia()
        .component("plugins/Editor")
        .equals("view.editor.pluginId", "markdown-pro");

    let saved = app
        .put(format!(
            "/files/{file_id}/plugin-bytes?revision={initial_etag}"
        ))
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .body("# Updated via Plugin\n".as_bytes().to_vec())
        .await;
    saved.assert_ok();
    let updated_entry: serde_json::Value = saved.json();
    assert_ne!(updated_entry["etag"], json!(initial_etag));

    let stale = app
        .put(format!(
            "/files/{file_id}/plugin-bytes?revision={initial_etag}"
        ))
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .body("stale".as_bytes().to_vec())
        .await;
    stale.assert_status(409);
}

#[laravel::test(app = plugin_app)]
async fn markdown_editor_plugin_uses_wasm_host_kv_and_edits_drive_files(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    install_markdown_editor_plugin(&app, &admin).await;

    let action = app
        .post("/plugins/markdown-pro/action")
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(json!({ "action": "status", "payload": {} }))
        .await;
    action.assert_ok();
    let body: serde_json::Value = action.json();
    assert_eq!(body["data"]["ok"], json!(true));

    let cloud = (*app.resolve::<Cloud>().await).clone();
    let stored = cloud
        .plugins
        .kv_get("markdown-pro", "editor", "last_ping")
        .await
        .expect("kv_get");
    assert_eq!(
        stored,
        Some(json!({ "engine": "markdown-pro", "ready": true }))
    );

    let (file_id, initial_etag) = create_markdown_file(&app, &admin, &cloud).await;
    assert_editor_roundtrip(&app, &admin, file_id, &initial_etag).await;
}

#[laravel::test(app = plugin_app)]
async fn wiki_and_projects_suite_plugins_toggle_in_store_with_one_click(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let member = support::member(&app, "alice", false).await;

    let off = app
        .put("/admin/plugins/wiki/enabled")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(json!({ "enabled": false }))
        .await;
    off.assert_ok();
    let off_json: serde_json::Value = off.json();
    assert_eq!(off_json["enabled"], json!(false));

    let blocked = app
        .get("/wiki")
        .acting_as(&member)
        .header("x-acloud-zone", "public")
        .await;
    blocked.assert_status(404);

    let on = app
        .put("/admin/plugins/wiki/enabled")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(json!({ "enabled": true }))
        .await;
    on.assert_ok();
    let on_json: serde_json::Value = on.json();
    assert_eq!(on_json["enabled"], json!(true));

    let restored = app
        .get("/wiki")
        .acting_as(&member)
        .header("x-acloud-zone", "public")
        .await;
    restored.assert_ok();
    for (url, home) in [("/apps/wiki", "/wiki"), ("/apps/projects", "/projects")] {
        app.get(url)
            .acting_as(&member)
            .header("x-acloud-zone", "admin")
            .await
            .assert_redirect_to(home);
    }
}
