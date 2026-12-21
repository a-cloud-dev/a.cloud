#![cfg(feature = "component-packages")]
#![expect(dead_code, clippy::expect_used)]

mod support;

use acloud_core::Cloud;
use acloud_core::plugins::PluginRegistry;
use acloud_plugins::{RegistryPackageEntry, build_acpkg, sha256_hex, sign_bytes};
use axum::{Router, routing::get};
use ed25519_dalek::SigningKey;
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

#[laravel::test(app = plugin_app)]
async fn authenticated_registry_stages_two_independent_components_without_grants(app: Application) {
    let admin = support::member(&app, "component-admin", true).await;
    let member = support::member(&app, "component-member", false).await;
    let cloud = app.resolve::<Cloud>().await;

    let mut digests = Vec::new();
    for (id, seed) in [("catalog-provider", 21), ("catalog-consumer", 71)] {
        let manifest = format!(
            "id = \"{id}\"\nname = \"Catalog Test\"\nversion = \"1.0.0\"\nruntime = \"component\"\nentry = \"component.wasm\"\n"
        );
        let component = wat::parse_str("(component)").expect("compile component");
        let bytes =
            build_acpkg(&manifest, None, &[("component.wasm", &component)]).expect("build package");
        digests.push(sha256_hex(&bytes));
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
            "downloadUrl": url, "sha256": sha256_hex(&bytes),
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

        let app_router = Router::new().route(
            "/component.acpkg",
            get(move || {
                let bytes = bytes.clone();
                async move { bytes }
            }),
        );
        let fixture = tokio::spawn(async move {
            axum::serve(listener, app_router)
                .await
                .expect("serve package");
        });

        let path = format!("/admin/store/{id}/install");
        app.post(&path)
            .acting_as(&member)
            .header("x-acloud-zone", "admin")
            .json(json!({ "registryId": registry_id }))
            .await
            .assert_forbidden();
        app.post(&path)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({ "registryId": registry_id }))
            .await
            .assert_forbidden();

        let trust = format!("/admin/store/registries/{registry_id}/component-trust");
        app.put(&trust)
            .acting_as(&member)
            .header("x-acloud-zone", "admin")
            .json(json!({ "trusted": true }))
            .await
            .assert_forbidden();
        app.put(&trust)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({ "trusted": true, "publicKeyEd25519": key }))
            .await
            .assert_unprocessable();
        app.put(&trust)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({ "trusted": true }))
            .await
            .assert_no_content();
        app.post(&path)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({ "registryId": registry_id, "grantedScopes": ["files:read"] }))
            .await
            .assert_unprocessable();
        let response = app
            .post(&path)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({ "registryId": registry_id }))
            .await;
        response.assert_ok();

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
                .active_component_binding(id, "fixture:catalog/read@1.0.0")
                .await
                .expect("read binding")
                .is_none()
        );
        assert!(
            !app.resolve::<acloud_plugins::PluginManager>()
                .await
                .is_loaded(id)
        );
        let desired = format!("/admin/plugins/{id}/component-desired");
        app.put(&desired)
            .acting_as(&member)
            .header("x-acloud-zone", "admin")
            .json(json!({ "enabled": true }))
            .await
            .assert_forbidden();
        app.put(&desired)
            .acting_as(&admin)
            .header("x-acloud-zone", "admin")
            .json(json!({ "enabled": true }))
            .await
            .assert_no_content();
        fixture.abort();
    }
    let consumer = "catalog-consumer";
    let provider = "catalog-provider";
    let interface = "fixture:catalog/read@1.0.0";
    let approval = || {
        json!({
            "consumerDigest": digests[1], "provider": provider,
            "providerDigest": digests[0], "interface": interface, "approved": true
        })
    };
    let approval_route = "/admin/plugins/catalog-consumer/component-binding";
    app.put(approval_route)
        .acting_as(&member)
        .header("x-acloud-zone", "admin")
        .json(approval())
        .await
        .assert_forbidden();
    let mut bad = approval();
    bad["interface"] = json!("fixture:catalog/read");
    app.put(approval_route)
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(bad)
        .await
        .assert_unprocessable();
    app.put(approval_route)
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(approval())
        .await
        .assert_no_content();
    let binding = acloud_core::plugins::ComponentBinding {
        consumer,
        consumer_digest: &digests[1],
        provider,
        provider_digest: &digests[0],
        interface_id: interface,
    };
    assert!(
        cloud
            .plugins
            .approved_component_binding(binding)
            .await
            .expect("approval")
            .is_some()
    );
    assert!(
        cloud
            .plugins
            .active_component_binding(consumer, interface)
            .await
            .expect("active read")
            .is_none()
    );
    let mut revoked = approval();
    revoked["approved"] = json!(false);
    app.put(approval_route)
        .acting_as(&admin)
        .header("x-acloud-zone", "admin")
        .json(revoked)
        .await
        .assert_no_content();
    assert!(
        cloud
            .plugins
            .approved_component_binding(binding)
            .await
            .expect("revoked approval")
            .is_none()
    );
}
