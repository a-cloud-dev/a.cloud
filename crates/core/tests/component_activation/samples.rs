use std::sync::LazyLock;

use acloud_apps::registries::ReadIndex;
use acloud_apps::withdrawals::Withdrawal;
use acloud_apps::{
    ArtifactRef, Change, ComponentArtifact, ComponentError, ComponentStaging, PluginRegistry, turn,
};
use acloud_core::iam::{By, Client};
use serde_json::{Value, json};

use crate::support::{SCOPE, World, authority_of};

static NOTHING: LazyLock<Value> = LazyLock::new(|| json!({}));
static OF_THE_APP: LazyLock<String> = LazyLock::new(|| authority_of("app"));

pub fn staging<'a>(app: &'a ArtifactRef, manifest: &'a serde_json::Value) -> ComponentStaging<'a> {
    ComponentStaging {
        artifact: ComponentArtifact {
            plugin_id: &app.plugin,
            version: "2.0.0",
            digest: "2222222222222222222222222222222222222222222222222222222222222222",
            blob_hash: "2222222222222222222222222222222222222222222222222222222222222222",
            authority: &OF_THE_APP,
        },
        manifest,
        imports: &[],
        exports: &[],
        migrations: &[],
        files: &[],
        registry_id: None,
        author: None,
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
        key_changes: &[],
    }
}

pub async fn permitted(
    world: &World,
    change: Change<'_>,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let mut tx = world.cloud.base.begin();
    acloud_apps::permit(&mut tx, SCOPE, change, by).await?;
    Ok(tx.commit().await?)
}

pub fn client() -> Client {
    Client {
        address: "192.0.2.7".to_owned(),
        agent: "test".to_owned(),
    }
}

pub async fn turned(world: &World, is_on: bool, by: &By<'_>) -> Result<(), ComponentError> {
    let mut tx = world.cloud.base.begin();
    turn(&mut tx, "base", is_on, by).await?;
    Ok(tx.commit().await?)
}

pub const fn is_forbidden(outcome: &Result<(), ComponentError>) -> bool {
    matches!(
        outcome,
        Err(ComponentError::Core(acloud_base::Error::Forbidden))
    )
}
