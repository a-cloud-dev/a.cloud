use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistryView {
    pub id: String,
    pub name: String,
    pub url: String,
    pub public_key_ed25519: String,
    pub enabled: bool,
    #[ts(type = "number | null")]
    pub synced_at: Option<i64>,
    #[ts(type = "number | null")]
    pub list_made_at: Option<i64>,
    pub is_list_old: bool,
    pub plugin_count: u32,
    pub sync_error: Option<String>,
    pub needs_key: bool,
    pub token: Option<RegistryTokenView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct RegistryTokenView {
    #[ts(type = "number")]
    pub set_at: i64,
    pub set_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginStoreView {
    pub registries: Vec<PluginRegistryView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateRegistryRequest {
    pub name: String,
    pub url: String,
    pub public_key_ed25519: String,
    pub token: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct RegistryTokenRequest {
    pub token: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ChooseFileRequest {
    #[ts(type = "number")]
    pub node: i64,
    pub write: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ChooseNewFolderRequest {
    pub name: String,
    pub write: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct GivenFileView {
    pub plugin: String,
    #[ts(type = "number")]
    pub node: i64,
    pub name: Option<String>,
    pub is_dir: bool,
    pub write: bool,
    #[ts(type = "number")]
    pub given_at: i64,
}
