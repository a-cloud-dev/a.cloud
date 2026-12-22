use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistryView {
    pub id: String,
    pub name: String,
    pub url: String,
    pub public_key_ed25519: String,
    pub enabled: bool,
    #[ts(type = "number | null")]
    pub synced_at: Option<i64>,
    pub plugin_count: u32,
    pub sync_error: Option<String>,
    pub needs_key: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginStoreView {
    pub registries: Vec<PluginRegistryView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateRegistryRequest {
    pub name: String,
    pub url: String,
    pub public_key_ed25519: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginApp {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub href: String,
}

pub fn export_plugin_types(config: &Config) -> Result<(), ExportError> {
    PluginApp::export_all(config)?;
    PluginRegistryView::export_all(config)?;
    PluginStoreView::export_all(config)?;
    CreateRegistryRequest::export_all(config)?;

    Ok(())
}
