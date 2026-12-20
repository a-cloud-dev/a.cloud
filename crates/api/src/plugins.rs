use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::{Config, ExportError, TS};

use crate::{NetworkZoneView, ResourceAccess, ZoneSummary};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "lowercase")]
pub enum PluginRuntime {
    #[default]
    Wasm,
    Http,
    Builtin,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "lowercase")]
pub enum PluginStatus {
    #[default]
    Active,
    Disabled,
    Error,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "kebab-case")]
pub enum PluginSlotMode {
    #[default]
    Declarative,
    RemoteUi,
    Canvas,
    Action,
    Engine,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum PluginConfigFieldType {
    #[default]
    Text,
    Url,
    Secret,
    Boolean,
    FolderPicker,
    Select,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginConfigFieldView {
    pub key: String,
    pub label: String,
    pub field_type: PluginConfigFieldType,
    pub required: bool,
    pub default_value: Option<String>,
    pub options: Vec<String>,
    pub has_value: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginSlotView {
    pub plugin_id: String,
    pub plugin_version: String,
    pub id: String,
    pub target: String,
    pub mode: PluginSlotMode,
    pub entry: String,
    pub title: String,
    pub access: ResourceAccess,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginMountView {
    #[ts(type = "number")]
    pub id: i64,
    pub plugin_id: String,
    pub mount_key: String,
    pub display_name: String,
    pub icon: String,
    pub access: ResourceAccess,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginSlotsResponse {
    pub slots: Vec<PluginSlotView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginEntityLinksResponse {
    pub links: Vec<PluginEntityLinkView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginMountsResponse {
    pub mounts: Vec<PluginMountView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginEntityLinkView {
    #[ts(type = "number")]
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
    #[ts(type = "unknown")]
    pub meta: Value,
    pub access: ResourceAccess,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginReleaseView {
    pub version: String,
    pub date: Option<String>,
    pub entries: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginCatalogItemView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub descriptions: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub changelog: Option<Vec<PluginReleaseView>>,
    pub category: String,
    pub runtime: PluginRuntime,
    pub icon_url: Option<String>,
    pub screenshots: Vec<String>,
    pub video_url: Option<String>,
    pub readme_url: Option<String>,
    pub home_url: Option<String>,
    pub author: String,
    pub registry_id: Option<String>,
    pub min_zone: String,
    pub depends_on: Vec<String>,
    pub scopes: Vec<String>,
    pub http_hosts: Vec<String>,
    pub installed: bool,
    pub enabled: bool,
    pub installed_version: Option<String>,
    pub builtin: bool,
    pub has_update: bool,
    pub status: PluginStatus,
    pub last_error: Option<String>,
    pub config_fields: Vec<PluginConfigFieldView>,
    pub slots: Vec<PluginSlotView>,
}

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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginStoreView {
    pub installed: Vec<PluginCatalogItemView>,
    pub catalog: Vec<PluginCatalogItemView>,
    pub registries: Vec<PluginRegistryView>,
    pub current_zone: ZoneSummary,
    pub zones: Vec<NetworkZoneView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginGrantView {
    pub scope: String,
    pub resource: String,
    #[ts(type = "number")]
    pub granted_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginDetailView {
    pub plugin: PluginCatalogItemView,
    pub grants: Vec<PluginGrantView>,
    pub config_values: BTreeMap<String, String>,
    pub zones: Vec<NetworkZoneView>,
    pub min_zone_id: String,
    pub outside_ui: String,
    pub mask_metadata: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct InstallPluginRequest {
    pub registry_id: Option<String>,
    pub min_zone_id: Option<String>,
    pub granted_scopes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct TogglePluginRequest {
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UpdatePluginConfigRequest {
    pub scope_kind: String,
    pub scope_id: String,
    pub values: BTreeMap<String, String>,
    pub clear_secrets: Vec<String>,
    pub min_zone_id: Option<String>,
    pub outside_ui: Option<String>,
    pub mask_metadata: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateRegistryRequest {
    pub name: String,
    pub url: String,
    pub public_key_ed25519: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginActionRequest {
    pub action: String,
    #[ts(type = "unknown")]
    pub payload: Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginActionResponse {
    pub ok: bool,
    pub message: Option<String>,
    #[ts(type = "unknown")]
    pub data: Value,
    #[ts(type = "unknown | null")]
    pub ui: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginNavItem {
    pub id: String,
    pub name: String,
    pub href: String,
    pub icon_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginEditorView {
    pub plugin_id: String,
    pub plugin_version: String,
    pub id: String,
    pub title: String,
    pub extensions: Vec<String>,
    pub mime_types: Vec<String>,
    pub mode: PluginSlotMode,
    pub entry: String,
    pub icon_url: Option<String>,
    pub capabilities: Vec<String>,
    pub access: ResourceAccess,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginEditorPageView {
    pub file: crate::FileEntry,
    #[ts(type = "number | null")]
    pub parent_id: Option<i64>,
    pub editor: PluginEditorView,
    pub can_edit: bool,
    pub server_tex: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub design_live: Option<bool>,
    pub revision: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginTestConnectionResponse {
    pub ok: bool,
    #[ts(type = "number")]
    pub latency_ms: u64,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateDesignRequest {
    #[ts(type = "number | null")]
    pub parent_id: Option<i64>,
    pub name: Option<String>,
}

pub fn export_plugin_types(config: &Config) -> Result<(), ExportError> {
    PluginRuntime::export_all(config)?;
    PluginStatus::export_all(config)?;
    PluginSlotMode::export_all(config)?;
    PluginConfigFieldType::export_all(config)?;
    PluginConfigFieldView::export_all(config)?;
    PluginSlotView::export_all(config)?;
    PluginMountView::export_all(config)?;
    PluginSlotsResponse::export_all(config)?;
    PluginEntityLinksResponse::export_all(config)?;
    PluginMountsResponse::export_all(config)?;
    PluginEntityLinkView::export_all(config)?;
    PluginReleaseView::export_all(config)?;
    PluginCatalogItemView::export_all(config)?;
    PluginRegistryView::export_all(config)?;
    PluginStoreView::export_all(config)?;
    PluginGrantView::export_all(config)?;
    PluginDetailView::export_all(config)?;
    InstallPluginRequest::export_all(config)?;
    TogglePluginRequest::export_all(config)?;
    UpdatePluginConfigRequest::export_all(config)?;
    CreateRegistryRequest::export_all(config)?;
    PluginActionRequest::export_all(config)?;
    PluginActionResponse::export_all(config)?;
    PluginNavItem::export_all(config)?;
    PluginEditorView::export_all(config)?;
    CreateDesignRequest::export_all(config)?;
    PluginEditorPageView::export_all(config)?;
    PluginTestConnectionResponse::export_all(config)?;

    Ok(())
}
