#![cfg(feature = "component-runtime")]
#![expect(dead_code, clippy::expect_used)]

mod support;

use acloud_core::{Cloud, plugins::PluginRegistry};
use acloud_plugins::{RegistryPackageEntry, build_acpkg, sha256_hex, sign_bytes};
use axum::{Router, routing::get};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::SigningKey;
use laravel::testing::prelude::*;

const PROVIDER: &str = "vertical-catalog-provider";
const CONSUMER: &str = "vertical-catalog-consumer";
const INTERFACE: &str = "vendor:catalog/inventory@2.3.1";
const ACTIVATE: &str = "/admin/plugins/components/activate";
const INVOKE: &str = "/admin/plugins/components/invoke";

fn plugin_app() -> Application {
    app::testing::configure_with_component_runtime()
        .with_envs([("ACLOUD_TRUST_ZONE_HEADER", "true")])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

#[laravel::test(app = plugin_app)]
#[ignore = "requires independently compiled provider and consumer fixtures"]
async fn signed_install_link_and_invoke_obey_current_binding(app: Application) {
    let admin = support::member(&app, "vertical-admin", true).await;
    let member = support::member(&app, "vertical-member", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let (pd, serving_provider) =
        install(&app, &cloud, &admin, PROVIDER, "VENDOR_PROVIDER", 24).await;
    let (cd, serving_consumer) =
        install(&app, &cloud, &admin, CONSUMER, "VENDOR_CONSUMER", 71).await;

    let activate = json!({
        "consumer": CONSUMER, "consumerDigest": cd, "provider": PROVIDER,
        "providerDigest": pd, "interfaceId": INTERFACE,
    });
    let call = json!({"consumer": CONSUMER, "interfaceId": INTERFACE, "path": "/lamp"});
    app.post(INVOKE)
        .acting_as(&member)
        .header("x-acloud-zone", "admin")
        .json(call.clone())
        .await
        .assert_forbidden();
    for id in [PROVIDER, CONSUMER] {
        app.put(&format!("/admin/plugins/{id}/component-desired"))
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({"enabled": true}))
            .await
            .assert_status(204);
    }
    app.post(ACTIVATE)
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(activate.clone())
        .await
        .assert_status(404);

    let policy = |approved| {
        json!({
            "consumerDigest": cd, "provider": PROVIDER, "providerDigest": pd,
            "interface": INTERFACE, "approved": approved,
        })
    };
    let approval_path = format!("/admin/plugins/{CONSUMER}/component-binding");
    for field in ["consumerDigest", "provider", "providerDigest", "interface"] {
        let mut invalid = policy(true);
        invalid[field] = json!("");
        app.put(&approval_path)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(invalid)
            .await
            .assert_status(422);
    }
    for field in [
        "consumer",
        "consumerDigest",
        "provider",
        "providerDigest",
        "interfaceId",
    ] {
        let mut invalid = activate.clone();
        invalid[field] = json!("");
        app.post(ACTIVATE)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(invalid)
            .await
            .assert_status(422);
    }
    app.put(&approval_path)
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(policy(true))
        .await
        .assert_status(204);
    app.post(ACTIVATE)
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(activate)
        .await
        .assert_ok()
        .assert_json_path("active", true);
    app.post(INVOKE)
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(call.clone())
        .await
        .assert_ok()
        .assert_json_path("status", 200)
        .assert_json_path("bodyBase64", STANDARD.encode("lamp:1599"));
    let mut empty_payload = call.clone();
    empty_payload["payload"] = json!("");
    app.post(INVOKE)
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(empty_payload)
        .await
        .assert_ok()
        .assert_json_path("status", 200)
        .assert_json_path("bodyBase64", STANDARD.encode("lamp:1599"));
    for field in ["consumer", "interfaceId", "path"] {
        let mut invalid = call.clone();
        invalid[field] = json!("");
        app.post(INVOKE)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(invalid)
            .await
            .assert_status(422);
    }

    app.put(&approval_path)
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(policy(false))
        .await
        .assert_status(204);
    assert!(
        cloud
            .plugins
            .active_component_binding(CONSUMER, INTERFACE)
            .await
            .expect("lookup active edge")
            .is_none()
    );
    app.post(INVOKE)
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(call)
        .await
        .assert_status(404);
    app::testing::stop_component_runtime(&app)
        .await
        .expect("shutdown");
    serving_provider.abort();
    serving_consumer.abort();
}

async fn install(
    app: &Application,
    cloud: &Cloud,
    actor: &app::support::Account,
    id: &str,
    fixture: &str,
    seed: u8,
) -> (String, tokio::task::JoinHandle<()>) {
    let path = std::env::var_os(fixture).expect("provide a separately compiled WASI component");
    let component = std::fs::read(path).expect("read WASI component");
    let manifest = format!(
        "id = \"{id}\"\nname = \"Catalog Vertical\"\nversion = \"1.0.0\"\nruntime = \"component\"\nentry = \"component.wasm\"\n"
    );
    let package =
        build_acpkg(&manifest, None, &[("component.wasm", &component)]).expect("build package");
    let signer = SigningKey::from_bytes(&[seed; 32]);
    let key = hex::encode(signer.verifying_key().to_bytes());
    let digest = sha256_hex(&package);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fixture");
    let url = format!(
        "http://{}/component.acpkg",
        listener.local_addr().expect("address")
    );
    let entry: RegistryPackageEntry = serde_json::from_value(json!({
        "id": id, "name": "Catalog Vertical", "version": "1.0.0", "runtime": "component",
        "downloadUrl": url, "sha256": digest, "signatureEd25519": sign_bytes(&package, &signer),
    }))
    .expect("registry entry");
    let registry_id = format!("{id}-registry");
    cloud
        .plugins
        .upsert_registry(&PluginRegistry {
            id: registry_id.clone(),
            name: registry_id.clone(),
            url,
            public_key_ed25519: key.clone(),
            enabled: true,
            etag: String::new(),
            cached_index_json: json!([entry]),
            synced_at: None,
        })
        .await
        .expect("seed operator registry");
    app.put(&format!(
        "/admin/store/registries/{registry_id}/component-trust"
    ))
    .acting_as(actor)
    .header("x-acloud-zone", "admin")
    .json(json!({"trusted": true}))
    .await
    .assert_status(204);
    let serving = tokio::spawn(async move {
        let routes = Router::new().route(
            "/component.acpkg",
            get(move || {
                let bytes = package.clone();
                async move { bytes }
            }),
        );
        axum::serve(listener, routes)
            .await
            .expect("serve package fixture");
    });
    app.post(&format!("/admin/store/{id}/install"))
        .acting_as(actor)
        .header("x-acloud-zone", "admin")
        .json(json!({"registryId": registry_id}))
        .await
        .assert_ok();
    (digest, serving)
}
