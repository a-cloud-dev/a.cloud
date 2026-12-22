#![expect(dead_code, clippy::expect_used)]

mod support;
#[path = "support/trust.rs"]
mod trust;

use acloud_core::Cloud;
use acloud_core::plugins::NewInstalledPlugin;
use acloud_plugins::sdk::{generate_keypair_hex, parse_signing_key};
use acloud_plugins::{build_acpkg, sha256_hex, sign_bytes};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

const PLUGIN_POLICY: &str = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline' 'wasm-unsafe-eval' blob:; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; frame-ancestors 'self'";
const REFUSED: [&str; 9] = [
    "worker",
    "sharedworker",
    "serviceworker",
    "audioworklet",
    "paintworklet",
    "script",
    "document",
    "object",
    "embed",
];
const FILES: [&str; 5] = ["run.js", "run.wasm", "page.html", "icon.svg", "paper.pdf"];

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

fn manifest(id: &str, contribution: &str) -> String {
    format!(
        "id = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\nruntime = \"builtin\"\n\n[network]\ndefault_min_zone = \"public\"\n\n{contribution}\n"
    )
}

fn package(manifest: &str) -> Vec<u8> {
    let assets = FILES.map(|name| format!("assets/{name}"));
    let files: Vec<(&str, &[u8])> = assets
        .iter()
        .map(|path| (path.as_str(), b"<svg/>".as_slice()))
        .collect();
    build_acpkg(manifest, None, &files).expect("build package")
}

async fn upload(app: &Application, admin: &app::support::Account, bytes: Vec<u8>) -> TestResponse {
    let (private, public) = generate_keypair_hex().expect("keys");
    let signature = sign_bytes(&bytes, &parse_signing_key(&private).expect("signing key"));
    trust::trust_plugin_key(app, &public).await;
    app.post("/admin/store/upload")
        .acting_as(admin)
        .header("x-acloud-zone", "admin")
        .header("x-acloud-signature", &signature)
        .header("accept", "application/json")
        .body(bytes)
        .await
}

async fn assert_isolated(app: &Application, url: &str) {
    for destination in ["image", "iframe", "empty"] {
        let served = app.get(url).header("sec-fetch-dest", destination).await;
        served.assert_ok();
        served.assert_header("content-security-policy", PLUGIN_POLICY);
        served.assert_header("x-content-type-options", "nosniff");
        assert!(
            served
                .headers()
                .get_all("vary")
                .iter()
                .any(|value| value == "sec-fetch-dest")
        );
    }
    for destination in REFUSED {
        let refused = app.get(url).header("sec-fetch-dest", destination).await;
        refused.assert_forbidden();
        refused.assert_header("content-security-policy", PLUGIN_POLICY);
        refused.assert_header("x-content-type-options", "nosniff");
    }
}

#[laravel::test(app = plugin_app)]
async fn plugin_bytes_have_an_opaque_origin_and_never_run_as_a_worker_or_script(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    upload(&app, &admin, package(&manifest("hostile", "")))
        .await
        .assert_ok();
    for name in FILES {
        assert_isolated(&app, &format!("/plugin-assets/hostile/1.0.0/assets/{name}")).await;
    }
}

#[laravel::test(app = plugin_app)]
async fn static_suite_plugin_files_are_isolated_however_the_path_is_spelled(app: Application) {
    let icon = "suite-plugins/projects/assets/icon.svg";
    for url in [
        format!("/{icon}"),
        format!("//{icon}"),
        "/suite%2Dplugins/projects/assets/icon.svg".to_owned(),
        "/./suite-plugins/projects/assets/icon.svg".to_owned(),
    ] {
        assert_isolated(&app, &url).await;
    }
}

#[laravel::test(app = plugin_app)]
async fn workers_built_from_the_core_keep_their_policy(app: Application) {
    let response = app
        .get("/build/assets/engine-worker.js")
        .header("sec-fetch-dest", "worker")
        .await;
    response.assert_header(
        "content-security-policy",
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'",
    );
}

#[laravel::test(app = plugin_app)]
async fn manifests_with_a_removed_kind_are_refused_with_the_reason(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    for (contribution, reason) in [
        (
            "[[contributes.slots]]\ntarget = \"app.main\"\nmode = \"remote-ui\"\nentry = \"assets/run.js\"",
            "remote-ui",
        ),
        (
            "[[contributes.editors]]\nid = \"document\"\nextensions = [\".docx\"]\nmode = \"engine\"\nentry = \"assets/run.js\"",
            "engine",
        ),
    ] {
        let refused = upload(&app, &admin, package(&manifest("old", contribution))).await;
        refused.assert_unprocessable();
        let body = refused.text();
        assert!(
            body.contains(reason) && body.contains("not supported"),
            "{body}"
        );
    }
    let cloud = app.resolve::<Cloud>().await;
    assert!(
        cloud
            .plugins
            .get_plugin("old")
            .await
            .expect("query")
            .is_none()
    );
}

async fn install_without_checks(app: &Application, manifest_toml: &str) {
    let bytes = package(manifest_toml);
    let cloud = app.resolve::<Cloud>().await;
    let manifest = acloud_plugins::PluginManifest::parse_toml(manifest_toml).expect("manifest");
    let stored = cloud
        .blobs
        .store(
            futures_util::stream::iter([Ok::<_, std::io::Error>(bytes.clone().into())]),
            None,
        )
        .await
        .expect("store package");
    cloud
        .plugins
        .upsert_plugin(&NewInstalledPlugin {
            id: manifest.id.clone(),
            version: manifest.version.clone(),
            source_registry_id: None,
            runtime: manifest.runtime.clone(),
            manifest_json: serde_json::to_value(&manifest).expect("json"),
            package_blob_hash: stored.hash,
            package_sha256: sha256_hex(&bytes),
            enabled: true,
            installed_by: None,
        })
        .await
        .expect("insert plugin");
}

#[laravel::test(app = plugin_app)]
async fn an_already_installed_plugin_with_removed_kinds_loads_and_is_not_offered(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    install_without_checks(
        &app,
        &manifest(
            "old",
            "[[contributes.slots]]\ntarget = \"app.main\"\nmode = \"remote-ui\"\nentry = \"assets/run.js\"\n\n[[contributes.editors]]\nid = \"document\"\nextensions = [\".docx\"]\nmode = \"engine\"\nentry = \"assets/run.js\"",
        ),
    )
    .await;

    app.get("/plugin-assets/old/1.0.0/assets/icon.svg")
        .await
        .assert_ok();
    let slots: serde_json::Value = app
        .get("/plugins/slots?target=app.main")
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .await
        .assert_ok()
        .json();
    assert_eq!(slots["slots"][0]["mode"], "unsupported");
    let manager = app.resolve::<acloud_plugins::PluginManager>().await;
    let cloud = app.resolve::<Cloud>().await;
    let snapshot = cloud.access.snapshot().await.expect("zones");
    let trust = acloud_core::access::resolve_trust(&snapshot, None, Some("public"), None);
    assert!(manager.active_editors(&snapshot, &trust).is_empty());
}
