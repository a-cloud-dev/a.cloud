#![expect(dead_code, clippy::expect_used)]

mod support;

use std::path::PathBuf;
use std::sync::Arc;

use acloud_core::Cloud;
use acloud_plugins::PluginManager;
use acloud_plugins::sdk::{
    build_signed_registry_index, generate_keypair_hex, pack_plugin_dir, parse_signing_key,
};
use axum::Router as AxumRouter;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::get;
use laravel::testing::prelude::*;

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

type RegistryState = Arc<(String, String, Vec<u8>, String)>;

struct RegistryFixture {
    pub_hex: String,
    base_url: String,
    _handle: tokio::task::JoinHandle<()>,
}

fn registry_router(state: RegistryState) -> AxumRouter {
    AxumRouter::new()
        .route(
            "/index.json",
            get({
                let state = Arc::clone(&state);
                move |headers: HeaderMap| {
                    let state = Arc::clone(&state);
                    async move {
                        if headers
                            .get(header::IF_NONE_MATCH)
                            .and_then(|v| v.to_str().ok())
                            == Some("\"v1\"")
                        {
                            return StatusCode::NOT_MODIFIED.into_response();
                        }
                        (StatusCode::OK, [(header::ETAG, "\"v1\"")], state.0.clone())
                            .into_response()
                    }
                }
            }),
        )
        .route(
            "/index.json.sig",
            get({
                let state = Arc::clone(&state);
                move || {
                    let sig = state.1.clone();
                    async move { sig }
                }
            }),
        )
        .route(
            "/packages/forms-1.0.0.acpkg",
            get({
                let state = Arc::clone(&state);
                move || {
                    let bytes = state.2.clone();
                    async move { bytes }
                }
            }),
        )
        .route(
            "/packages/forms/README.md",
            get({
                let state = Arc::clone(&state);
                move || {
                    let md = state.3.clone();
                    async move { md }
                }
            }),
        )
}

async fn start_signed_registry() -> RegistryFixture {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind local registry");
    let addr = listener.local_addr().expect("local addr");
    let base_url = format!("http://{addr}");

    let (priv_hex, pub_hex) = generate_keypair_hex().expect("generate signing key");
    let signing_key = parse_signing_key(&priv_hex).expect("parse signing key");
    let plugin_dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lighthouse/forms");
    let built = pack_plugin_dir(&plugin_dir, Some(&signing_key)).expect("pack forms");
    let tmp = tempfile::tempdir().expect("tempdir");
    let pkg_path = tmp.path().join("forms-1.0.0.acpkg");
    std::fs::write(&pkg_path, &built.bytes).expect("write acpkg");
    let (_, index_json, index_sig) = build_signed_registry_index(
        "Local Test Registry",
        &format!("{base_url}/packages"),
        &[pkg_path],
        &signing_key,
    )
    .expect("build index");
    let readme = std::fs::read_to_string(plugin_dir.join("README.md")).expect("read readme");

    let state = Arc::new((index_json, index_sig, built.bytes, readme));
    let app = registry_router(state);
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    RegistryFixture {
        pub_hex,
        base_url,
        _handle: handle,
    }
}

#[laravel::test(app = plugin_app)]
async fn official_registry_is_seeded_and_one_click_sync_install_populates_nav(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let seeded = cloud
        .plugins
        .list_registries()
        .await
        .expect("list registries");
    assert!(seeded.iter().any(|reg| reg.id == "official"));

    let fixture = start_signed_registry().await;
    let added = app
        .post("/admin/store/registries")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(json!({
            "name": "Local Mirror",
            "url": format!("{}/index.json", fixture.base_url),
            "publicKeyEd25519": fixture.pub_hex,
        }))
        .await;
    added.assert_ok();

    let synced = app
        .post("/admin/store/registries/local-mirror/sync")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .await;
    synced.assert_ok();
    let store: serde_json::Value = synced.json();
    let catalog = store["catalog"].as_array().expect("catalog array");
    assert!(catalog.iter().any(|entry| entry["id"] == "forms"));

    let readme_resp = app
        .get("/admin/store/catalog/forms/readme")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .await;
    readme_resp.assert_ok();
    assert!(readme_resp.text().contains("Forms & Surveys"));

    let installed = app
        .post("/admin/store/forms/install")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(json!({
            "registryId": "local-mirror",
            "minZoneId": "public",
            "grantedScopes": ["storage:collections", "ai:tools"],
        }))
        .await;
    installed.assert_ok();

    let manager = app.resolve::<PluginManager>().await;
    let nav = manager.active_nav_items();
    assert!(
        nav.iter()
            .any(|item| item.id == "forms" && item.href == "/apps/forms")
    );
}

#[laravel::test(app = plugin_app)]
async fn a_registry_that_cannot_be_read_is_added_and_says_why(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let added = app
        .post("/admin/store/registries")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(json!({
            "name": "Gone",
            "url": "http://127.0.0.1:1/index.json",
            "publicKeyEd25519": "a".repeat(64),
        }))
        .await;
    added.assert_ok();
    let view: serde_json::Value = added.json();
    assert!(
        view["syncError"]
            .as_str()
            .is_some_and(|why| !why.is_empty()),
        "{view}"
    );
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let kept = cloud.plugins.list_registries().await.expect("list");
    assert!(kept.iter().any(|registry| registry.id == "gone"));
}

#[laravel::test(app = plugin_app)]
async fn a_registry_without_a_key_is_not_added(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    for key in ["", "abc"] {
        let added = app
            .post("/admin/store/registries")
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({
                "name": "Open",
                "url": "http://127.0.0.1:1/index.json",
                "publicKeyEd25519": key,
            }))
            .await;
        assert_eq!(added.status(), 422, "{}", added.text());
    }
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let kept = cloud.plugins.list_registries().await.expect("list");
    assert!(!kept.iter().any(|registry| registry.id == "open"));
}
