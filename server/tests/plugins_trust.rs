#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use acloud_core::plugins::PluginRegistry;
use acloud_plugins::sdk::{generate_keypair_hex, parse_signing_key};
use acloud_plugins::{
    InstallOptions, PluginError, PluginManager, build_acpkg, sha256_hex, sign_bytes,
};
use axum::routing::get;
use laravel::testing::prelude::*;

const MANIFEST: &str = r#"
id = "trust-demo"
name = "Trust Demo"
version = "1.0.0"
runtime = "wasm"
entry = "plugin.wasm"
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

struct Signed {
    bytes: Vec<u8>,
    key: String,
    signature: String,
}

fn signed_package() -> Signed {
    let (secret, key) = generate_keypair_hex().expect("generate key");
    let signing = parse_signing_key(&secret).expect("parse key");
    let wasm = wat::parse_str("(module)").expect("compile wat");
    let bytes = build_acpkg(MANIFEST, Some(&wasm), &[]).expect("build package");
    let signature = sign_bytes(&bytes, &signing);
    Signed {
        bytes,
        key,
        signature,
    }
}

async fn put_registry(app: &Application, id: &str, key: &str) {
    save_registry(app, id, key, true).await;
}

async fn disable_registry(app: &Application, id: &str, key: &str) {
    save_registry(app, id, key, false).await;
}

async fn save_registry(app: &Application, id: &str, key: &str, enabled: bool) {
    let cloud = (*app.resolve::<Cloud>().await).clone();
    cloud
        .plugins
        .upsert_registry(&PluginRegistry {
            id: id.to_owned(),
            name: id.to_owned(),
            url: "http://127.0.0.1:9/index.json".to_owned(),
            public_key_ed25519: key.to_owned(),
            enabled,
            etag: String::new(),
            cached_index_json: json!([]),
            synced_at: None,
            sync_error: String::new(),
        })
        .await
        .expect("registry");
}

async fn upload(
    app: &Application,
    admin: &app::support::Account,
    bytes: Vec<u8>,
    headers: &[(&str, &str)],
) -> u16 {
    let mut request = app
        .post("/admin/store/upload")
        .acting_as(admin)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json");
    for (name, value) in headers {
        request = request.header(name, *value);
    }
    request.body(bytes).await.status().as_u16()
}

async fn installed(app: &Application) -> bool {
    let cloud = (*app.resolve::<Cloud>().await).clone();
    cloud
        .plugins
        .get_plugin("trust-demo")
        .await
        .expect("plugin lookup")
        .is_some()
}

#[laravel::test(app = plugin_app)]
async fn unsigned_upload_is_refused(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let package = signed_package();
    put_registry(&app, "trusted", &package.key).await;
    assert_eq!(upload(&app, &admin, package.bytes, &[]).await, 422);
    assert!(!installed(&app).await);
}

#[laravel::test(app = plugin_app)]
async fn a_key_supplied_by_the_client_grants_no_trust(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let trusted = signed_package();
    put_registry(&app, "trusted", &trusted.key).await;
    let foreign = signed_package();
    let headers = [
        ("x-acloud-public-key", foreign.key.as_str()),
        ("x-acloud-signature", foreign.signature.as_str()),
    ];
    assert_eq!(upload(&app, &admin, foreign.bytes, &headers).await, 422);
    assert!(!installed(&app).await);
}

async fn refuses_other_bytes_and_keys(
    app: &Application,
    admin: &app::support::Account,
    package: &Signed,
) {
    let mut tampered = package.bytes.clone();
    if let Some(last) = tampered.last_mut() {
        *last ^= 0xff;
    }
    let signature = [("x-acloud-signature", package.signature.as_str())];
    assert_eq!(upload(app, admin, tampered, &signature).await, 422);
    let foreign = signed_package();
    let wrong = [("x-acloud-signature", foreign.signature.as_str())];
    assert_eq!(upload(app, admin, package.bytes.clone(), &wrong).await, 422);
    assert!(!installed(app).await);
}

#[laravel::test(app = plugin_app)]
async fn upload_needs_a_trusted_key_over_the_exact_bytes(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let package = signed_package();
    let signature = [("x-acloud-signature", package.signature.as_str())];
    let status = upload(&app, &admin, package.bytes.clone(), &signature).await;
    assert_eq!(status, 422, "no key is configured yet");

    put_registry(&app, "trusted", &package.key).await;
    refuses_other_bytes_and_keys(&app, &admin, &package).await;

    assert_eq!(upload(&app, &admin, package.bytes, &signature).await, 200);
    assert!(installed(&app).await);
}

#[laravel::test(app = plugin_app)]
async fn a_registry_without_a_key_cannot_be_added_or_refreshed(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    for key in [serde_json::Value::Null, json!(""), json!("not-a-key")] {
        app.post("/admin/store/registries")
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .header("accept", "application/json")
            .json(json!({
                "name": "Keyless",
                "url": "http://127.0.0.1:9/index.json",
                "publicKeyEd25519": key,
            }))
            .await
            .assert_unprocessable();
    }
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let rows = cloud.plugins.list_registries().await.expect("registries");
    assert!(!rows.iter().any(|row| row.id == "keyless"));

    put_registry(&app, "legacy", "").await;
    app.post("/admin/store/registries/legacy/sync")
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .await
        .assert_unprocessable();
}

async fn serve(bytes: Vec<u8>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    let router = axum::Router::new().route(
        "/package.acpkg",
        get(move || {
            let bytes = bytes.clone();
            async move { bytes }
        }),
    );
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    format!("http://{address}/package.acpkg")
}

async fn cache_entry(app: &Application, registry: &str, package: &Signed) {
    let url = serve(package.bytes.clone()).await;
    let cloud = (*app.resolve::<Cloud>().await).clone();
    let entries = json!([{
        "id": "trust-demo",
        "name": "Trust Demo",
        "version": "1.0.0",
        "downloadUrl": url,
        "sha256": sha256_hex(&package.bytes),
        "signatureEd25519": package.signature,
    }]);
    cloud
        .plugins
        .update_registry_cache(registry, "\"1\"", &entries)
        .await
        .expect("cache");
}

async fn install(app: &Application, admin: &app::support::Account, registry: &str) -> u16 {
    app.post("/admin/store/trust-demo/install")
        .acting_as(admin)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .json(json!({ "registryId": registry }))
        .await
        .status()
        .as_u16()
}

#[laravel::test(app = plugin_app)]
async fn a_registry_install_is_verified_against_that_registry_key_only(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let package = signed_package();
    let other = signed_package();
    for (registry, key) in [
        ("keyless", ""),
        ("other", other.key.as_str()),
        ("owner", package.key.as_str()),
    ] {
        put_registry(&app, registry, key).await;
        cache_entry(&app, registry, &package).await;
    }
    assert_eq!(install(&app, &admin, "keyless").await, 422);
    assert_eq!(install(&app, &admin, "other").await, 422);
    assert!(!installed(&app).await);
    assert_eq!(install(&app, &admin, "owner").await, 200);
    assert!(installed(&app).await);
}

#[laravel::test(app = plugin_app)]
async fn the_plugin_manager_ignores_the_keys_of_disabled_and_other_registries(app: Application) {
    let package = signed_package();
    let other = signed_package();
    put_registry(&app, "owner", &package.key).await;
    put_registry(&app, "other", &other.key).await;
    let manager = app.resolve::<PluginManager>().await;
    let from_other = InstallOptions {
        source_registry_id: Some("other".to_owned()),
        ..InstallOptions::default()
    };
    let refused = manager
        .install_acpkg(&package.bytes, &package.signature, from_other)
        .await;
    assert!(matches!(refused, Err(PluginError::InvalidSignature(_))));
    disable_registry(&app, "owner", &package.key).await;
    let refused = manager
        .install_acpkg(
            &package.bytes,
            &package.signature,
            InstallOptions::default(),
        )
        .await;
    assert!(matches!(refused, Err(PluginError::InvalidSignature(_))));
    assert!(!installed(&app).await);
}
