#![expect(clippy::expect_used)]

use acloud_core::Cloud;
use laravel::testing::prelude::*;

pub async fn trust_plugin_key(app: &Application, public_key_hex: &str) {
    let cloud = app.resolve::<Cloud>().await;
    cloud
        .plugins
        .upsert_registry(&acloud_core::plugins::PluginRegistry {
            id: format!("trusted-{public_key_hex}"),
            name: "Trusted test publisher".to_owned(),
            url: "http://127.0.0.1:9/index.json".to_owned(),
            public_key_ed25519: public_key_hex.to_owned(),
            enabled: true,
            etag: String::new(),
            cached_index_json: serde_json::json!([]),
            synced_at: None,
            sync_error: String::new(),
        })
        .await
        .expect("trusted key");
}
