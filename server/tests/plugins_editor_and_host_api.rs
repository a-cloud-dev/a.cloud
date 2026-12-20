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

const DESIGN_LINK_MANIFEST: &str = r#"
id = "design"
name = "Design"
version = "1.0.0"
runtime = "wasm"
entry = "plugin.wasm"

[network]
default_min_zone = "public"

[capabilities]
scopes = ["storage:kv"]

[[contributes.editors]]
id = "design"
title = "Design"
extensions = [".figcraft"]
mode = "engine"
entry = "assets/design-worker.js"
capabilities = ["view", "edit", "acloud-design-engine-v1"]
"#;

fn plugin_app() -> Application {
    plugin_app_with_worker("")
}

fn plugin_app_with_worker(worker: &str) -> Application {
    app::testing::configure()
        .with_envs([
            ("ACLOUD_TRUST_ZONE_HEADER", "true"),
            ("ACLOUD_DESIGN_LIVE_WORKER", worker),
            ("APP_URL", "http://localhost"),
        ])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

fn plugin_app_opted_in() -> Application {
    plugin_app_with_worker("/bin/true")
}

#[laravel::test(app = plugin_app)]
async fn live_design_route_is_not_available_without_explicit_worker_configuration(
    app: Application,
) {
    let member = support::member(&app, "live-default-off", true).await;
    app.get("/files/1/design-live")
        .acting_as(&member)
        .header("origin", "http://localhost")
        .await
        .assert_not_found();
}

#[laravel::test(app = plugin_app_opted_in)]
async fn live_design_route_refuses_guests_and_untrusted_origins_before_upgrade(app: Application) {
    let member = support::member(&app, "live-origin-check", true).await;
    app.get("/files/1/design-live")
        .header("origin", "http://localhost")
        .await
        .assert_redirect_to("/login");
    for origin in ["null", "https://other.invalid", "http://localhost:9000"] {
        app.get("/files/1/design-live")
            .acting_as(&member)
            .header("origin", origin)
            .await
            .assert_forbidden();
    }
}

async fn install_editor_plugin(app: &Application, admin: &Account, manifest: &str) {
    let (priv_hex, pub_hex) = generate_keypair_hex();
    let signing_key = parse_signing_key(&priv_hex).expect("parse signing key");
    let wasm = wat::parse_str(KV_EDITOR_WAT).expect("compile wat");
    let pkg = build_acpkg(
        manifest,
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
    install_editor_plugin(&app, &admin, EDITOR_MANIFEST).await;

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
async fn a_design_editor_link_respects_current_drive_access(app: Application) {
    let owner = support::member(&app, "owner", true).await;
    let colleague = support::member(&app, "colleague", false).await;
    install_editor_plugin(&app, &owner, DESIGN_LINK_MANIFEST).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files.root(owner.user.id).await.expect("Drive root");
    let uploaded = app
        .put(format!(
            "/files?parentId={}&name=private.figcraft",
            root.node.id
        ))
        .acting_as(&owner)
        .header("content-type", "application/octet-stream")
        .header("accept", "application/json")
        .body(b"private design".to_vec())
        .await;
    uploaded.assert_created();
    let file_id = uploaded.json()["id"].as_i64().expect("file id");
    let link = format!("/files/{file_id}/edit/design");
    app.get(&link).await.assert_redirect_to("/login");
    app.get(&link).acting_as(&owner).await.assert_ok();
    app.get(&link)
        .acting_as(&colleague)
        .await
        .assert_not_found();

    let share = app
        .post(format!("/files/{file_id}/shares"))
        .acting_as(&owner)
        .json(json!({
            "grantee": { "kind": "user", "id": colleague.user.id },
            "role": "viewer", "expiresAt": null, "password": null
        }))
        .await;
    share.assert_created();
    let share_id = share.json()["id"].as_i64().expect("share id");
    app.get(&link)
        .acting_as(&colleague)
        .await
        .assert_ok()
        .assert_inertia()
        .component("plugins/Editor")
        .equals("view.canEdit", false);

    app.delete(format!("/shares/{share_id}"))
        .acting_as(&owner)
        .await
        .assert_no_content();
    app.get(&link)
        .acting_as(&colleague)
        .await
        .assert_not_found();
}

#[laravel::test(app = plugin_app)]
async fn wiki_and_projects_suite_plugins_install_and_toggle_in_store(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let member = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;

    app.get("/app-store").await.assert_redirect_to("/login");
    for path in ["/app-store", "/app-store?view=installed", "/admin/store"] {
        app.get(path).acting_as(&member).await.assert_forbidden();
    }
    app.get("/admin/store")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/app-store");

    app.get("/app-store")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .await
        .assert_ok()
        .assert_inertia()
        .component("plugins/Store")
        .equals("store.catalog.0.installed", false)
        .equals("store.catalog.1.installed", false);

    for id in ["wiki", "projects"] {
        let home = format!("/{id}");
        let alias = format!("/apps/{id}");
        let install = format!("/admin/store/{id}/install");
        let toggle = format!("/admin/plugins/{id}/enabled");

        for actor in [&admin, &member] {
            app.get(&home).acting_as(actor).await.assert_not_found();
            app.get(&alias).acting_as(actor).await.assert_not_found();
        }
        app.put(&toggle)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({ "enabled": true }))
            .await
            .assert_not_found();
        app.post(&install)
            .acting_as(&member)
            .header("x-acloud-zone", "admin")
            .json(json!({}))
            .await
            .assert_forbidden();

        let installed = app
            .post(&install)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({}))
            .await;
        installed.assert_ok();
        assert_eq!(installed.json()["installed"], json!(true));
        assert_eq!(installed.json()["enabled"], json!(true));
        app.get(&home).acting_as(&member).await.assert_ok();
        let data_url = if id == "projects" {
            app.post("/projects")
                .acting_as(&member)
                .from("/projects")
                .json(json!({ "key": "KEEP", "name": "Keep me", "kind": "scrum" }))
                .await
                .assert_created();
            "/projects/KEEP/board".to_owned()
        } else {
            use acloud_core::wiki::{SpaceFields, SpaceStarter};
            let fields = SpaceFields {
                name: "Keep me".to_owned(),
                key: "KEEP".to_owned(),
                ..SpaceFields::default()
            };
            let space = cloud
                .wiki
                .create_space(member.user.id, &fields, SpaceStarter::Blank, "en")
                .await
                .expect("wiki space");
            format!("/wiki/pages/{}", space.home_page_id.expect("wiki home"))
        };
        app.get(&data_url).acting_as(&member).await.assert_ok();
        app.get(&alias)
            .acting_as(&member)
            .header("x-acloud-zone", "admin")
            .await
            .assert_redirect_to(&home);

        let off = app
            .put(&toggle)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({ "enabled": false }))
            .await;
        off.assert_ok();
        assert_eq!(off.json()["installed"], json!(true));
        assert_eq!(off.json()["enabled"], json!(false));
        assert_eq!(
            cloud
                .instance
                .suite_app_states()
                .await
                .expect("stored state")
                .get(id),
            Some(&false)
        );
        for actor in [&admin, &member] {
            app.get(&home).acting_as(actor).await.assert_not_found();
            app.get(&alias).acting_as(actor).await.assert_not_found();
            app.get("/account")
                .acting_as(actor)
                .await
                .assert_inertia()
                .contains("instance.disabledApps", id);
        }

        let reinstall = app
            .post(&install)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({}))
            .await;
        reinstall.assert_ok();
        assert_eq!(reinstall.json()["enabled"], json!(false));

        let on = app
            .put(&toggle)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({ "enabled": true }))
            .await;
        on.assert_ok();
        assert_eq!(on.json()["enabled"], json!(true));
        app.get(&home).acting_as(&member).await.assert_ok();
        app.get(&data_url).acting_as(&member).await.assert_ok();
    }
}

const DESIGN_MANIFEST: &str = r#"
id = "design"
name = "Design"
version = "1.0.0"
description = "Test native design format"
runtime = "wasm"
entry = "plugin.wasm"

[network]
default_min_zone = "public"

[capabilities]
scopes = ["files:read", "files:write"]

[[contributes.editors]]
id = "design"
title = "Design"
extensions = [".figcraft"]
mime_types = ["application/vnd.figcraft+zip"]
mode = "engine"
entry = "assets/design-worker.js"
capabilities = ["view", "edit", "acloud-design-engine-v1"]

[[contributes.editors]]
id = "figma-import"
title = "Figma import"
extensions = [".fig"]
mode = "engine"
entry = "assets/design-worker.js"
capabilities = ["view", "acloud-design-engine-v1"]
"#;

#[laravel::test(app = plugin_app)]
async fn design_creation_uses_the_installed_blank_and_fig_originals_are_import_only(
    app: Application,
) {
    let admin = support::member(&app, "admin", true).await;
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files.root(admin.user.id).await.expect("root");
    let parent = cloud
        .files
        .create_dir(admin.user.id, root.node.id, "Board mockups")
        .await
        .expect("folder");
    let request = json!({"parentId": parent.node.id, "name": "Homepage"});
    app.post("/files/designs")
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(request.clone())
        .await
        .assert_not_found();

    let (private, public) = generate_keypair_hex();
    let signing_key = parse_signing_key(&private).expect("signing key");
    let wasm = wat::parse_str(KV_EDITOR_WAT).expect("compile wat");
    let seed = include_bytes!("fixtures/design/blank.figcraft");
    let package = build_acpkg(
        DESIGN_MANIFEST,
        Some(&wasm),
        &[
            ("assets/design-worker.js", b"export {};"),
            ("assets/blank.figcraft", seed),
        ],
    )
    .expect("build package");
    let signature = sign_bytes(&package, &signing_key);
    app.post("/admin/store/upload")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .header("x-acloud-public-key", &public)
        .header("x-acloud-signature", &signature)
        .body(package)
        .await
        .assert_ok();

    let original = app
        .put(format!(
            "/files?parentId={}&name=Homepage.fig",
            parent.node.id
        ))
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .header("content-type", "application/octet-stream")
        .header("accept", "application/json")
        .body(b"Figma original".to_vec())
        .await;
    original.assert_created();
    let original_id = original.json()["id"].as_i64().expect("original id");
    app.get(format!("/files/{original_id}/edit/design"))
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .await
        .assert_ok()
        .assert_inertia()
        .component("plugins/Editor")
        .equals("view.editor.id", "figma-import")
        .equals("view.canEdit", false);

    let created = app
        .post("/files/designs")
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(request.clone())
        .await;
    let children = cloud
        .files
        .children(admin.user.id, parent.node.id)
        .await
        .expect("folder contents");
    let design = children
        .iter()
        .find(|entry| entry.name == "Homepage.figcraft")
        .expect("native design");
    let editor_url = format!("/files/{}/edit/design", design.node.id);
    created.assert_redirect_to(&editor_url);
    assert_eq!(design.node.mime, "application/vnd.figcraft+zip");
    assert_eq!(children.len(), 2);
    let blob = design.node.blob.as_deref().expect("native design blob");
    let saved = cloud.files.blobs().path(blob).expect("blob path");
    let saved_bytes = tokio::fs::read(saved).await.expect("blank bytes");
    assert_eq!(saved_bytes.as_slice(), seed.as_slice());
    app.get(&editor_url)
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .await
        .assert_ok()
        .assert_inertia()
        .component("plugins/Editor")
        .equals("view.editor.id", "design");

    app.put("/admin/plugins/design/enabled")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(json!({"enabled": false}))
        .await
        .assert_ok();
    app.post("/files/designs")
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(request)
        .await
        .assert_not_found();
}
