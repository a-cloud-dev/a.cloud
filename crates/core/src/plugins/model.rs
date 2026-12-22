use serde_json::Value;
use sqlx::FromRow;

#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct PluginRegistry {
    pub id: String,
    pub name: String,
    pub url: String,
    pub public_key_ed25519: String,
    pub enabled: bool,
    pub etag: String,
    pub cached_index_json: Value,
    pub synced_at: Option<i64>,
    pub sync_error: String,
}

impl PluginRegistry {
    pub fn needs_key(&self) -> bool {
        !is_registry_key(&self.public_key_ed25519)
    }
}

pub fn is_registry_key(candidate: &str) -> bool {
    let candidate = candidate.trim();
    candidate.len() == 64 && candidate.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct PluginArtwork {
    pub app: String,
    pub path: String,
    pub sha256: String,
    pub blob_hash: String,
    pub media_type: String,
    pub size: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct InstalledPlugin {
    pub id: String,
    pub version: String,
    pub source_registry_id: Option<String>,
    pub runtime: String,
    pub manifest_json: Value,
    pub package_blob_hash: String,
    pub package_sha256: String,
    pub enabled: bool,
    pub status: String,
    pub last_error: Option<String>,
    pub installed_by: Option<i64>,
    pub installed_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug)]
pub struct NewInstalledPlugin {
    pub id: String,
    pub version: String,
    pub source_registry_id: Option<String>,
    pub runtime: String,
    pub manifest_json: Value,
    pub package_blob_hash: String,
    pub package_sha256: String,
    pub enabled: bool,
    pub installed_by: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct PluginGrant {
    pub plugin_id: String,
    pub scope: String,
    pub resource: String,
    pub granted_by: Option<i64>,
    pub granted_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct PluginConfigEntry {
    pub plugin_id: String,
    pub scope_kind: String,
    pub scope_id: String,
    pub key: String,
    pub value_ciphertext: String,
    pub is_secret: bool,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct PluginCollectionRow {
    pub id: i64,
    pub plugin_id: String,
    pub collection: String,
    pub owner_id: Option<i64>,
    pub data_json: Value,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct PluginEntityLink {
    pub id: i64,
    pub plugin_id: String,
    pub target_kind: String,
    pub target_id: String,
    pub external_kind: String,
    pub external_id: String,
    pub title: String,
    pub status: String,
    pub tone: String,
    pub url: Option<String>,
    pub meta_json: Value,
    pub updated_at: i64,
}

#[derive(Clone, Debug)]
pub struct NewEntityLink {
    pub plugin_id: String,
    pub target_kind: String,
    pub target_id: String,
    pub external_kind: String,
    pub external_id: String,
    pub title: String,
    pub status: String,
    pub tone: String,
    pub url: Option<String>,
    pub meta_json: Value,
}

#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct PluginMount {
    pub id: i64,
    pub plugin_id: String,
    pub user_id: Option<i64>,
    pub mount_key: String,
    pub display_name: String,
    pub icon: String,
    pub config_json: Value,
}

#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct PluginOutboxEvent {
    pub id: i64,
    pub plugin_id: String,
    pub target_zone: String,
    pub event_type: String,
    pub payload_json: Value,
    pub attempts: i32,
    pub next_run_at: i64,
    pub locked_at: Option<i64>,
    pub last_error: Option<String>,
}
