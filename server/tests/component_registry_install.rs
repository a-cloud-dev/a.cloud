#![cfg(feature = "component-packages")]
#![expect(dead_code, clippy::expect_used)]

mod support;

use acloud_core::Cloud;
use acloud_core::plugins::{ComponentBinding, PluginRegistry};
use acloud_plugins::{RegistryPackageEntry, build_acpkg, sha256_hex, sign_bytes};
use axum::{Router, routing::get};
use ed25519_dalek::SigningKey;
use laravel::testing::prelude::*;
use serde_json::Value;

const CONSUMER: &str = "catalog-consumer";
const PROVIDER: &str = "catalog-provider";
const INTERFACE: &str = "fixture:catalog/read@1.0.0";
const APPROVAL: &str = "/admin/plugins/catalog-consumer/component-binding";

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

struct People {
    admin: app::support::Account,
    member: app::support::Account,
}

struct Offer {
    registry_id: String,
    key: String,
    digest: String,
    serving: tokio::task::JoinHandle<()>,
}

async fn put(app: &Application, actor: &app::support::Account, path: &str, body: Value) -> u16 {
    app.put(path)
        .acting_as(actor)
        .header("x-acloud-zone", "admin")
        .json(body)
        .await
        .status()
        .as_u16()
}

async fn post(app: &Application, actor: &app::support::Account, path: &str, body: Value) -> u16 {
    app.post(path)
        .acting_as(actor)
        .header("x-acloud-zone", "admin")
        .json(body)
        .await
        .status()
        .as_u16()
}

async fn publish(cloud: &Cloud, id: &str, seed: u8) -> Offer {
    let manifest = format!(
        "id = \"{id}\"\nname = \"Catalog Test\"\nversion = \"1.0.0\"\nruntime = \"component\"\nentry = \"component.wasm\"\n"
    );
    let component = wat::parse_str("(component)").expect("compile component");
    let bytes =
        build_acpkg(&manifest, None, &[("component.wasm", &component)]).expect("build package");
    let digest = sha256_hex(&bytes);
    let signer = SigningKey::from_bytes(&[seed; 32]);
    let key = hex::encode(signer.verifying_key().to_bytes());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind package fixture");
    let url = format!(
        "http://{}/component.acpkg",
        listener.local_addr().expect("address")
    );
    let entry: RegistryPackageEntry = serde_json::from_value(json!({
        "id": id, "name": "Catalog Test", "version": "1.0.0", "runtime": "component",
        "downloadUrl": url, "sha256": digest,
        "signatureEd25519": sign_bytes(&bytes, &signer),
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
    let routes = Router::new().route(
        "/component.acpkg",
        get(move || {
            let bytes = bytes.clone();
            async move { bytes }
        }),
    );
    let serving = tokio::spawn(async move {
        axum::serve(listener, routes).await.expect("serve package");
    });
    Offer {
        registry_id,
        key,
        digest,
        serving,
    }
}

async fn install_needs_admin_and_trust(app: &Application, people: &People, id: &str, o: &Offer) {
    let path = format!("/admin/store/{id}/install");
    let install = json!({ "registryId": o.registry_id });
    assert_eq!(post(app, &people.member, &path, install.clone()).await, 403);
    assert_eq!(post(app, &people.admin, &path, install.clone()).await, 403);

    let trust = format!("/admin/store/registries/{}/component-trust", o.registry_id);
    let trusted = json!({ "trusted": true });
    assert_eq!(put(app, &people.member, &trust, trusted.clone()).await, 403);
    let with_key = json!({ "trusted": true, "publicKeyEd25519": o.key });
    assert_eq!(put(app, &people.admin, &trust, with_key).await, 422);
    assert_eq!(put(app, &people.admin, &trust, trusted).await, 204);
    let scoped = json!({ "registryId": o.registry_id, "grantedScopes": ["files:read"] });
    assert_eq!(post(app, &people.admin, &path, scoped).await, 422);
    assert_eq!(post(app, &people.admin, &path, install).await, 200);
}

async fn assert_staged_without_grants(app: &Application, cloud: &Cloud, id: &str) {
    let row = cloud
        .plugins
        .get_plugin(id)
        .await
        .expect("lookup staged")
        .expect("staged");
    assert_eq!(row.runtime, "component");
    assert!(!row.enabled);
    assert!(
        cloud
            .plugins
            .active_component_binding(id, INTERFACE)
            .await
            .expect("read binding")
            .is_none()
    );
    let manager = app.resolve::<acloud_plugins::PluginManager>().await;
    assert!(!manager.is_loaded(id));
}

async fn stage(app: &Application, cloud: &Cloud, people: &People, id: &str, seed: u8) -> String {
    let offer = publish(cloud, id, seed).await;
    install_needs_admin_and_trust(app, people, id, &offer).await;
    assert_staged_without_grants(app, cloud, id).await;
    let desired = format!("/admin/plugins/{id}/component-desired");
    let enabled = json!({ "enabled": true });
    assert_eq!(
        put(app, &people.member, &desired, enabled.clone()).await,
        403
    );
    assert_eq!(put(app, &people.admin, &desired, enabled).await, 204);
    offer.serving.abort();
    offer.digest
}

async fn approved(cloud: &Cloud, binding: ComponentBinding<'_>) -> bool {
    cloud
        .plugins
        .approved_component_binding(binding)
        .await
        .expect("approval")
        .is_some()
}

async fn approve_then_revoke(
    app: &Application,
    cloud: &Cloud,
    people: &People,
    provider_digest: &str,
    consumer_digest: &str,
) {
    let approval = |interface: &str, approved: bool| {
        json!({
            "consumerDigest": consumer_digest, "provider": PROVIDER,
            "providerDigest": provider_digest, "interface": interface, "approved": approved
        })
    };
    let member = put(app, &people.member, APPROVAL, approval(INTERFACE, true)).await;
    assert_eq!(member, 403);
    let unversioned = approval("fixture:catalog/read", true);
    assert_eq!(put(app, &people.admin, APPROVAL, unversioned).await, 422);
    let granted = approval(INTERFACE, true);
    assert_eq!(put(app, &people.admin, APPROVAL, granted).await, 204);
    let binding = ComponentBinding {
        consumer: CONSUMER,
        consumer_digest,
        provider: PROVIDER,
        provider_digest,
        interface_id: INTERFACE,
    };
    assert!(approved(cloud, binding).await);
    assert!(
        cloud
            .plugins
            .active_component_binding(CONSUMER, INTERFACE)
            .await
            .expect("active read")
            .is_none()
    );
    let revoked = approval(INTERFACE, false);
    assert_eq!(put(app, &people.admin, APPROVAL, revoked).await, 204);
    assert!(!approved(cloud, binding).await);
}

#[laravel::test(app = plugin_app)]
async fn authenticated_registry_stages_two_independent_components_without_grants(app: Application) {
    let people = People {
        admin: support::member(&app, "component-admin", true).await,
        member: support::member(&app, "component-member", false).await,
    };
    let cloud = app.resolve::<Cloud>().await;
    let provider_digest = stage(&app, &cloud, &people, PROVIDER, 21).await;
    let consumer_digest = stage(&app, &cloud, &people, CONSUMER, 71).await;
    approve_then_revoke(&app, &cloud, &people, &provider_digest, &consumer_digest).await;
}
