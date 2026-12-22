#![cfg(feature = "component-runtime")]
#![expect(dead_code, clippy::expect_used)]

#[path = "support/components.rs"]
mod components;
mod support;

use acloud_core::{Cloud, plugins::PluginRegistry};
use acloud_plugins::{RegistryPackageEntry, build_acpkg, sha256_hex, sign_bytes};
use axum::{Router, routing::get};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use components::Fixture;
use ed25519_dalek::SigningKey;
use laravel::testing::prelude::*;
use serde_json::Value;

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

struct Scene {
    app: Application,
    admin: app::support::Account,
    provider_digest: String,
    consumer_digest: String,
}

impl Scene {
    async fn put(&self, path: &str, body: Value) -> u16 {
        self.app
            .put(path)
            .acting_as(&self.admin)
            .header("x-acloud-zone", "admin")
            .json(body)
            .await
            .status()
            .as_u16()
    }

    async fn post(&self, path: &str, body: Value) -> u16 {
        self.app
            .post(path)
            .acting_as(&self.admin)
            .header("x-acloud-zone", "admin")
            .json(body)
            .await
            .status()
            .as_u16()
    }

    fn policy(&self, approved: bool) -> Value {
        json!({
            "consumerDigest": self.consumer_digest, "provider": PROVIDER,
            "providerDigest": self.provider_digest, "interface": INTERFACE, "approved": approved,
        })
    }

    fn activation(&self) -> Value {
        json!({
            "consumer": CONSUMER, "consumerDigest": self.consumer_digest, "provider": PROVIDER,
            "providerDigest": self.provider_digest, "interfaceId": INTERFACE,
        })
    }

    async fn desired(&self, id: &str, enabled: bool) {
        let path = format!("/admin/plugins/{id}/component-desired");
        assert_eq!(self.put(&path, json!({"enabled": enabled})).await, 204);
    }

    async fn assert_answers(&self, request: Value) {
        self.app
            .post(INVOKE)
            .acting_as(&self.admin)
            .header("x-acloud-zone", "admin")
            .json(request)
            .await
            .assert_ok()
            .assert_json_path("status", 200)
            .assert_json_path("bodyBase64", STANDARD.encode("lamp:1599"));
    }
}

fn call() -> Value {
    json!({"consumer": CONSUMER, "interfaceId": INTERFACE, "path": "/lamp"})
}

async fn assert_blank_fields_are_refused(
    send: impl AsyncFn(Value) -> u16,
    valid: Value,
    fields: &[&str],
) {
    for field in fields {
        let mut invalid = valid.clone();
        invalid[*field] = json!("");
        assert_eq!(send(invalid).await, 422, "{field}");
    }
}

async fn activate_after_approval(scene: &Scene) {
    for id in [PROVIDER, CONSUMER] {
        scene.desired(id, true).await;
    }
    assert_eq!(scene.post(ACTIVATE, scene.activation()).await, 404);
    let approval = format!("/admin/plugins/{CONSUMER}/component-binding");
    assert_blank_fields_are_refused(
        async |body| scene.put(&approval, body).await,
        scene.policy(true),
        &["consumerDigest", "provider", "providerDigest", "interface"],
    )
    .await;
    assert_blank_fields_are_refused(
        async |body| scene.post(ACTIVATE, body).await,
        scene.activation(),
        &[
            "consumer",
            "consumerDigest",
            "provider",
            "providerDigest",
            "interfaceId",
        ],
    )
    .await;
    assert_eq!(scene.put(&approval, scene.policy(true)).await, 204);
    scene
        .app
        .post(ACTIVATE)
        .acting_as(&scene.admin)
        .header("x-acloud-zone", "admin")
        .json(scene.activation())
        .await
        .assert_ok()
        .assert_json_path("active", true);
}

async fn invoke_the_active_binding(scene: &Scene) {
    scene.assert_answers(call()).await;
    let mut empty_payload = call();
    empty_payload["payload"] = json!("");
    scene.assert_answers(empty_payload).await;
    assert_blank_fields_are_refused(
        async |body| scene.post(INVOKE, body).await,
        call(),
        &["consumer", "interfaceId", "path"],
    )
    .await;
}

async fn disable_and_revoke_stop_dispatch(scene: &Scene, cloud: &Cloud) {
    for enabled in [false, true] {
        scene.desired(PROVIDER, enabled).await;
        assert_eq!(scene.post(INVOKE, call()).await, 404);
    }
    let approval = format!("/admin/plugins/{CONSUMER}/component-binding");
    assert_eq!(scene.put(&approval, scene.policy(false)).await, 204);
    assert!(
        cloud
            .plugins
            .active_component_binding(CONSUMER, INTERFACE)
            .await
            .expect("lookup active edge")
            .is_none()
    );
    assert_eq!(scene.post(INVOKE, call()).await, 404);
}

#[laravel::test(app = plugin_app)]
async fn signed_install_link_and_invoke_obey_current_binding(app: Application) {
    let admin = support::member(&app, "vertical-admin", true).await;
    let member = support::member(&app, "vertical-member", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let (provider_digest, serving_provider) =
        install(&app, &cloud, &admin, PROVIDER, Fixture::Provider, 24).await;
    let (consumer_digest, serving_consumer) =
        install(&app, &cloud, &admin, CONSUMER, Fixture::Consumer, 71).await;
    app.post(INVOKE)
        .acting_as(&member)
        .header("x-acloud-zone", "admin")
        .json(call())
        .await
        .assert_forbidden();
    let scene = Scene {
        app,
        admin,
        provider_digest,
        consumer_digest,
    };
    activate_after_approval(&scene).await;
    invoke_the_active_binding(&scene).await;
    disable_and_revoke_stop_dispatch(&scene, &cloud).await;
    app::testing::stop_component_runtime(&scene.app)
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
    fixture: Fixture,
    seed: u8,
) -> (String, tokio::task::JoinHandle<()>) {
    let component = components::build(fixture).expect("build component fixture");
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
    app.put(format!(
        "/admin/store/registries/{registry_id}/component-trust"
    ))
    .acting_as(actor)
    .header("x-acloud-zone", "admin")
    .json(json!({"trusted": true}))
    .await
    .assert_status(204);
    let serving = serve(listener, package);
    app.post(format!("/admin/store/{id}/install"))
        .acting_as(actor)
        .header("x-acloud-zone", "admin")
        .json(json!({"registryId": registry_id}))
        .await
        .assert_ok();
    (digest, serving)
}

fn serve(listener: tokio::net::TcpListener, package: Vec<u8>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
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
    })
}
