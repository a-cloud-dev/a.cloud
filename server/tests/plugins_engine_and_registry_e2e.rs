#![expect(dead_code, clippy::expect_used)]

mod support;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::plugins::PluginRegistry;
use acloud_plugins::sdk::{build_signed_registry_index, generate_keypair_hex, parse_signing_key};
use acloud_plugins::{build_acpkg, sign_bytes, verify_signature};
use laravel::testing::prelude::*;

const ENGINE_PLUGIN_WAT: &str = r#"
(module
  (memory (export "memory") 1)
  (func (export "acloud_health") (result i32) (i32.const 1))
  (func (export "acloud_alloc") (param i32) (result i32) (i32.const 64))
  (func (export "acloud_call") (param i32 i32 i32 i32) (result i64) (i64.const 0))
)
"#;

const DOCS_ENGINE_MANIFEST: &str = r#"
id = "docs-editor"
name = "Docs Engine"
version = "2.0.0"
description = "Real Rust/WASM DOCX engine plugin"
runtime = "wasm"
entry = "plugin.wasm"
icon = "assets/icon.svg"

[network]
default_min_zone = "public"

[capabilities]
scopes = ["storage:kv", "files:read", "files:write"]

[[contributes.editors]]
id = "document"
title = "Docs Engine"
extensions = [".docx"]
mime_types = ["application/vnd.openxmlformats-officedocument.wordprocessingml.document"]
mode = "engine"
entry = "assets/worker.js"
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

async fn assert_collection_crud(app: &Application, user_id: i64) {
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let inserted = cloud
        .plugins
        .collection_insert("docs-editor", "prefs", Some(user_id), &json!({"zoom": 110}))
        .await
        .expect("collection insert");
    let updated = cloud
        .plugins
        .collection_update("docs-editor", "prefs", inserted.id, &json!({"zoom": 125}))
        .await
        .expect("collection update")
        .expect("updated row");
    assert_eq!(updated.data_json["zoom"], json!(125));
    let deleted = cloud
        .plugins
        .collection_delete("docs-editor", "prefs", inserted.id)
        .await
        .expect("collection delete");
    assert!(deleted);
}

#[laravel::test(app = plugin_app)]
async fn modular_wasm_engine_plugin_serves_worker_and_wasm_assets_with_worker_csp(
    app: Application,
) {
    let admin = support::member(&app, "admin", true).await;
    let (priv_hex, pub_hex) = generate_keypair_hex();
    let signing_key = parse_signing_key(&priv_hex).expect("parse signing key");
    let wasm = wat::parse_str(ENGINE_PLUGIN_WAT).expect("compile wat");
    let fake_engine_wasm = b"\x00asm\x01\x00\x00\x00";
    let pkg = build_acpkg(
        DOCS_ENGINE_MANIFEST,
        Some(&wasm),
        &[
            ("assets/icon.svg", b"<svg/>"),
            ("assets/worker.js", b"export default {};"),
            ("assets/acloud_editor_wasm_bg.wasm", fake_engine_wasm),
        ],
    )
    .expect("build engine acpkg");
    let sig_hex = sign_bytes(&pkg, &signing_key);

    app.post("/admin/store/upload")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .header("x-acloud-public-key", &pub_hex)
        .header("x-acloud-signature", &sig_hex)
        .body(pkg)
        .await
        .assert_ok();

    let worker = app
        .get("/plugin-assets/docs-editor/2.0.0/assets/worker.js")
        .await;
    worker.assert_ok();
    worker.assert_header("content-type", "application/javascript; charset=utf-8");
    worker.assert_header(
        "content-security-policy",
        "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'",
    );

    let engine_wasm = app
        .get("/plugin-assets/docs-editor/2.0.0/assets/acloud_editor_wasm_bg.wasm")
        .await;
    engine_wasm.assert_ok();
    engine_wasm.assert_header("content-type", "application/wasm");
    assert_eq!(engine_wasm.text().as_bytes(), fake_engine_wasm);

    assert_collection_crud(&app, admin.user.id).await;
}

#[laravel::test(app = plugin_app)]
async fn catalog_shows_verified_packaged_logo_before_install(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let member = support::member(&app, "member", false).await;
    let (secret, public_key) = generate_keypair_hex();
    let signer = parse_signing_key(&secret).expect("signer");
    let manifest = r#"
id = "visual"
name = "Visual"
version = "1.0.0"
description = "Fallback"
icon = "assets/visual.svg"
screenshots = ["docs/board.webp"]

[descriptions]
de = "Visuelles Arbeiten"
en = "Visual workspace"

[[changelog]]
version = "1.0.0"
date = "2024-02-29"

[changelog.entries]
de = ["Erste Version"]
en = ["First release"]
"#;
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'/>";
    let screenshot = b"fixture picture";
    let bytes = build_acpkg(
        manifest,
        Some(b"\0asm\x01\0\0\0"),
        &[("assets/visual.svg", svg), ("docs/board.webp", screenshot)],
    )
    .expect("package");
    let temp = tempfile::tempdir().expect("package directory");
    let file = temp.path().join("visual.acpkg");
    std::fs::write(&file, &bytes).expect("write package");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let (index, _, _) =
        build_signed_registry_index("Test", &base, &[file], &signer).expect("registry index");
    let requests = Arc::new(AtomicUsize::new(0));
    let observed = requests.clone();
    let route = axum::Router::new().route(
        "/visual.acpkg",
        axum::routing::get(move || async move {
            observed.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(100)).await;
            bytes
        }),
    );
    let upstream = tokio::spawn(async move { axum::serve(listener, route).await });
    let cloud = app.resolve::<Cloud>().await;
    let registry = PluginRegistry {
        id: "fixture".to_owned(),
        name: "Fixture".to_owned(),
        url: format!("{base}/index.json"),
        public_key_ed25519: public_key,
        enabled: true,
        etag: String::new(),
        cached_index_json: json!(index.packages),
        synced_at: None,
    };
    cloud
        .plugins
        .upsert_registry(&registry)
        .await
        .expect("registry cache");

    let logo = "/admin/store/catalog/fixture/visual/media/logo";
    app.get("/app-store")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("store.catalog.2.descriptions.de", "Visuelles Arbeiten")
        .equals("store.catalog.2.changelog.0.entries.de.0", "Erste Version")
        .equals("store.catalog.2.iconUrl", logo);
    let screen = "/admin/store/catalog/fixture/visual/media/screenshot-0";
    let (response, picture) = tokio::join!(
        app.get(logo).acting_as(&admin),
        app.get(screen).acting_as(&admin),
    );
    response.assert_ok();
    picture.assert_ok();
    picture.assert_header("content-type", "image/webp");
    assert_eq!(picture.text().as_bytes(), screenshot);
    assert_eq!(requests.load(Ordering::SeqCst), 1);
    response.assert_header("content-type", "image/svg+xml");
    response.assert_header("x-content-type-options", "nosniff");
    response.assert_header("cache-control", "private, no-store");
    assert_eq!(response.text().as_bytes(), svg);
    app.get(logo).acting_as(&admin).await.assert_ok();
    assert_eq!(requests.load(Ordering::SeqCst), 1);
    app.get(logo).acting_as(&member).await.assert_forbidden();
    assert_catalog_cache_invalidation(&app, &cloud, &admin, registry, &requests).await;
    assert!(
        cloud
            .plugins
            .get_plugin("visual")
            .await
            .expect("store")
            .is_none()
    );
    upstream.abort();
}

async fn assert_catalog_cache_invalidation(
    app: &Application,
    cloud: &Cloud,
    admin: &app::support::Account,
    mut registry: PluginRegistry,
    requests: &AtomicUsize,
) {
    let logo = "/admin/store/catalog/fixture/visual/media/logo";
    registry.enabled = false;
    cloud
        .plugins
        .upsert_registry(&registry)
        .await
        .expect("disable registry");
    app.get(logo).acting_as(admin).await.assert_not_found();
    assert_eq!(requests.load(Ordering::SeqCst), 1);
    registry.enabled = true;
    registry.public_key_ed25519 = generate_keypair_hex().1;
    cloud
        .plugins
        .upsert_registry(&registry)
        .await
        .expect("rotate key");
    assert!(!app.get(logo).acting_as(admin).await.status().is_success());
    assert_eq!(requests.load(Ordering::SeqCst), 2);
    cloud
        .plugins
        .update_registry_cache("fixture", "", &json!([]))
        .await
        .expect("remove cached entry");
    app.get(logo).acting_as(admin).await.assert_not_found();
    assert_eq!(requests.load(Ordering::SeqCst), 2);
}

async fn upload_signed_registry_pkg(
    app: &Application,
    admin: &app::support::Account,
    reg_dir: &Path,
    pub_hex: &str,
    entry: &serde_json::Value,
) {
    let dl = entry["downloadUrl"].as_str().expect("downloadUrl");
    let file = dl.rsplit('/').next().expect("filename");
    let sig = entry["signatureEd25519"].as_str().expect("signature");
    let bytes = std::fs::read(reg_dir.join("packages").join(file)).expect("read acpkg");
    verify_signature(&bytes, pub_hex, sig).expect("verify acpkg signature");
    app.post("/admin/store/upload")
        .acting_as(admin)
        .header("x-acloud-zone", "admin")
        .header("x-acloud-public-key", pub_hex)
        .header("x-acloud-signature", sig)
        .body(bytes)
        .await
        .assert_ok();
}

async fn assert_live_wasm_actions(app: &Application, admin: &app::support::Account) {
    let wiki: serde_json::Value = app
        .post("/plugins/wiki/action")
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .json(json!({ "action": "bootstrap", "payload": {} }))
        .await
        .assert_ok()
        .json();
    assert_eq!(wiki["data"]["ok"], json!(true));
    assert!(
        !wiki["data"]["spaces"]
            .as_array()
            .expect("spaces")
            .is_empty()
    );

    let projects: serde_json::Value = app
        .post("/plugins/projects/action")
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .json(json!({ "action": "bootstrap", "payload": {} }))
        .await
        .assert_ok()
        .json();
    assert_eq!(projects["data"]["ok"], json!(true));
    assert!(
        !projects["data"]["issues"]
            .as_array()
            .expect("issues")
            .is_empty()
    );

    let md: serde_json::Value = app
        .post("/plugins/markdown-pro/action")
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .json(json!({ "action": "prefs.get", "payload": {} }))
        .await
        .assert_ok()
        .json();
    assert_eq!(md["data"]["ok"], json!(true));
}

#[laravel::test(app = plugin_app)]
async fn real_signed_registry_packages_install_and_execute_end_to_end(app: Application) {
    let Ok(dir) = std::env::var("ACLOUD_REGISTRY_DIR") else {
        return;
    };
    let reg_dir = Path::new(&dir);
    let pub_hex = std::fs::read_to_string(reg_dir.join("public.key")).expect("read public.key");
    let pub_hex = pub_hex.trim();
    let index_bytes = std::fs::read(reg_dir.join("index.json")).expect("read index.json");
    let index_sig = std::fs::read_to_string(reg_dir.join("index.json.sig")).expect("read sig");
    verify_signature(&index_bytes, pub_hex, index_sig.trim()).expect("verify index.json.sig");

    let index: serde_json::Value = serde_json::from_slice(&index_bytes).expect("parse index");
    let admin = support::member(&app, "admin", true).await;
    for id in ["wiki", "projects"] {
        app.post(format!("/admin/store/{id}/install"))
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({}))
            .await
            .assert_ok();
    }
    let targets = [
        "wiki",
        "projects",
        "markdown-pro",
        "docs-editor",
        "sheets-editor",
        "slides-editor",
        "pdf-editor",
    ];
    for entry in index["packages"].as_array().expect("packages") {
        let id = entry["id"].as_str().expect("id");
        if targets.contains(&id) {
            upload_signed_registry_pkg(&app, &admin, reg_dir, pub_hex, entry).await;
        }
    }

    assert_live_wasm_actions(&app, &admin).await;

    for (id, ver) in [
        ("docs-editor", "2.0.0"),
        ("sheets-editor", "2.0.0"),
        ("slides-editor", "2.0.0"),
        ("pdf-editor", "1.0.0"),
    ] {
        app.get(format!("/plugin-assets/{id}/{ver}/assets/worker.js"))
            .await
            .assert_ok();
        app.get(format!(
            "/plugin-assets/{id}/{ver}/assets/acloud_editor_wasm_bg.wasm"
        ))
        .await
        .assert_ok();
    }
}
