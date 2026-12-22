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
