use std::sync::LazyLock;

use acloud_apps::registries::ReadIndex;
use acloud_apps::withdrawals::Withdrawal;
use acloud_apps::{ArtifactRef, ComponentArtifact, ComponentStaging, PluginRegistry};
use serde_json::{Value, json};

static NOTHING: LazyLock<Value> = LazyLock::new(|| json!({}));

pub fn staging<'a>(app: &'a ArtifactRef, manifest: &'a serde_json::Value) -> ComponentStaging<'a> {
    ComponentStaging {
        artifact: ComponentArtifact {
            plugin_id: &app.plugin,
            version: "2.0.0",
            digest: "2222222222222222222222222222222222222222222222222222222222222222",
            blob_hash: "2222222222222222222222222222222222222222222222222222222222222222",
            authority: "authority-app",
        },
        manifest,
        imports: &[],
        exports: &[],
        migrations: &[],
        files: &[],
        registry_id: None,
    }
}

pub fn source() -> PluginRegistry {
    PluginRegistry {
        id: "source".to_owned(),
        name: "Source".to_owned(),
        url: "https://plugins.example.test/index.json".to_owned(),
        public_key_ed25519: "a".repeat(64),
        enabled: true,
        etag: String::new(),
        cached_index_json: json!({}),
        synced_at: None,
        sync_error: String::new(),
    }
}

pub fn index(made_at: Option<i64>, withdrawn: &[Withdrawal]) -> ReadIndex<'_> {
    ReadIndex {
        etag: "",
        content: &NOTHING,
        made_at,
        withdrawn,
    }
}
