use std::collections::BTreeMap;

#[cfg(feature = "runtime")]
use acloud_api::{
    PluginCatalogItemView, PluginConfigFieldType, PluginConfigFieldView, PluginRuntime,
    PluginSlotMode, PluginSlotView, PluginStatus, ResourceAccess,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{PluginError, Result};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkSection {
    #[serde(default = "default_zone")]
    pub default_min_zone: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default = "default_worker_pool")]
    pub worker_pool: String,
    #[serde(default)]
    pub allow_cross_zone_write_only: bool,
}

fn default_zone() -> String {
    "vpn".to_owned()
}

fn default_worker_pool() -> String {
    "zone".to_owned()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilitiesSection {
    #[serde(default)]
    pub http: Vec<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigFieldSpec {
    #[serde(rename = "type", default = "default_field_type")]
    pub field_type: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
}

fn default_field_type() -> String {
    "text".to_owned()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigSection {
    #[serde(default)]
    pub instance: BTreeMap<String, ConfigFieldSpec>,
    #[serde(default)]
    pub project: BTreeMap<String, ConfigFieldSpec>,
    #[serde(default)]
    pub folder: BTreeMap<String, ConfigFieldSpec>,
    #[serde(default)]
    pub user: BTreeMap<String, ConfigFieldSpec>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotContribution {
    #[serde(default)]
    pub id: String,
    pub target: String,
    #[serde(default = "default_slot_mode")]
    pub mode: String,
    #[serde(default)]
    pub entry: String,
    #[serde(default)]
    pub title: String,
}

fn default_slot_mode() -> String {
    "declarative".to_owned()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolContribution {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub write: bool,
    #[serde(default = "default_tool_params")]
    pub parameters: Value,
}

fn default_tool_params() -> Value {
    serde_json::json!({"type": "object", "properties": {}})
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributesSection {
    #[serde(default)]
    pub smart_links: Vec<String>,
    #[serde(default)]
    pub webhooks: Vec<String>,
    #[serde(default)]
    pub automation_triggers: Vec<String>,
    #[serde(default)]
    pub automation_actions: Vec<String>,
    #[serde(default)]
    pub slots: Vec<SlotContribution>,
    #[serde(default)]
    pub ai_tools: Vec<ToolContribution>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_min_acloud")]
    pub min_acloud: String,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_runtime")]
    pub runtime: String,
    #[serde(default = "default_entry")]
    pub entry: String,
    #[serde(default)]
    pub http_endpoint: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub screenshots: Vec<String>,
    #[serde(default)]
    pub video: Option<String>,
    #[serde(default)]
    pub readme: Option<String>,
    #[serde(default)]
    pub network: NetworkSection,
    #[serde(default)]
    pub capabilities: CapabilitiesSection,
    #[serde(default)]
    pub config: ConfigSection,
    #[serde(default)]
    pub contributes: ContributesSection,
}

fn default_min_acloud() -> String {
    "0.5.0".to_owned()
}

fn default_category() -> String {
    "productivity".to_owned()
}

fn default_runtime() -> String {
    "wasm".to_owned()
}

fn default_entry() -> String {
    "plugin.wasm".to_owned()
}

impl PluginManifest {
    pub fn parse_toml(raw: &str) -> Result<Self> {
        let parsed: Self =
            toml::from_str(raw).map_err(|error| PluginError::InvalidManifest(error.to_string()))?;
        parsed.validate()?;
        Ok(parsed)
    }

    pub fn validate(&self) -> Result<()> {
        if !valid_plugin_id(&self.id) {
            return Err(PluginError::InvalidManifest(format!(
                "invalid plugin id `{}`",
                self.id
            )));
        }
        if self.name.trim().is_empty() || self.name.len() > 80 {
            return Err(PluginError::InvalidManifest(
                "plugin name must be 1..=80 characters".to_owned(),
            ));
        }
        if self.version.trim().is_empty() || self.version.len() > 32 {
            return Err(PluginError::InvalidManifest(
                "plugin version must be 1..=32 characters".to_owned(),
            ));
        }
        if !matches!(self.runtime.as_str(), "wasm" | "http" | "builtin") {
            return Err(PluginError::InvalidManifest(format!(
                "unsupported runtime `{}`",
                self.runtime
            )));
        }
        if self.runtime == "http" && self.http_endpoint.as_deref().unwrap_or("").is_empty() {
            return Err(PluginError::InvalidManifest(
                "http runtime requires http_endpoint".to_owned(),
            ));
        }
        Ok(())
    }
}

#[cfg(feature = "runtime")]
impl PluginManifest {
    pub fn runtime_enum(&self) -> PluginRuntime {
        match self.runtime.as_str() {
            "http" => PluginRuntime::Http,
            "builtin" => PluginRuntime::Builtin,
            _ => PluginRuntime::Wasm,
        }
    }

    pub fn config_field_views(&self, present_keys: &[String]) -> Vec<PluginConfigFieldView> {
        self.config
            .instance
            .iter()
            .map(|(key, spec)| PluginConfigFieldView {
                key: key.clone(),
                label: spec.label.clone().unwrap_or_else(|| key.clone()),
                field_type: parse_field_type(&spec.field_type),
                required: spec.required,
                default_value: spec.default.clone(),
                options: spec.options.clone(),
                has_value: present_keys.iter().any(|present| present == key),
            })
            .collect()
    }

    pub fn slot_views(&self, access: &ResourceAccess) -> Vec<PluginSlotView> {
        self.contributes
            .slots
            .iter()
            .enumerate()
            .map(|(index, slot)| PluginSlotView {
                plugin_id: self.id.clone(),
                plugin_version: self.version.clone(),
                id: if slot.id.is_empty() {
                    format!("slot-{index}")
                } else {
                    slot.id.clone()
                },
                target: slot.target.clone(),
                mode: parse_slot_mode(&slot.mode),
                entry: slot.entry.clone(),
                title: if slot.title.is_empty() {
                    self.name.clone()
                } else {
                    slot.title.clone()
                },
                access: access.clone(),
            })
            .collect()
    }

    pub fn to_catalog_view(
        &self,
        installed: bool,
        enabled: bool,
        status: PluginStatus,
        last_error: Option<String>,
        registry_id: Option<String>,
        present_keys: &[String],
    ) -> PluginCatalogItemView {
        let asset_url = |path: &str| {
            format!(
                "/plugin-assets/{}/{}/{}",
                self.id,
                self.version,
                path.trim_start_matches('/')
            )
        };
        let icon_url = self.icon.as_deref().map(asset_url);
        let screenshots = self
            .screenshots
            .iter()
            .map(|path| asset_url(path))
            .collect();
        let video_url = self.video.as_deref().map(asset_url);
        let readme_url = self.readme.as_deref().map(asset_url);
        let home_url = self
            .contributes
            .slots
            .iter()
            .any(|slot| slot.target == "app.main")
            .then(|| format!("/apps/{}", self.id));
        PluginCatalogItemView {
            id: self.id.clone(),
            name: self.name.clone(),
            version: self.version.clone(),
            description: self.description.clone(),
            category: self.category.clone(),
            runtime: self.runtime_enum(),
            icon_url,
            screenshots,
            video_url,
            readme_url,
            home_url,
            author: self.author.clone(),
            registry_id,
            min_zone: self.network.default_min_zone.clone(),
            depends_on: self.network.depends_on.clone(),
            scopes: self.capabilities.scopes.clone(),
            http_hosts: self.capabilities.http.clone(),
            installed,
            enabled,
            installed_version: installed.then(|| self.version.clone()),
            builtin: self.runtime == "builtin",
            has_update: false,
            status,
            last_error,
            config_fields: self.config_field_views(present_keys),
            slots: self.slot_views(&ResourceAccess::Available),
        }
    }
}

pub fn valid_plugin_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
}

#[cfg(feature = "runtime")]
fn parse_field_type(raw: &str) -> PluginConfigFieldType {
    match raw {
        "url" => PluginConfigFieldType::Url,
        "secret" => PluginConfigFieldType::Secret,
        "boolean" => PluginConfigFieldType::Boolean,
        "folder_picker" => PluginConfigFieldType::FolderPicker,
        "select" => PluginConfigFieldType::Select,
        _ => PluginConfigFieldType::Text,
    }
}

#[cfg(feature = "runtime")]
fn parse_slot_mode(raw: &str) -> PluginSlotMode {
    match raw {
        "remote-ui" => PluginSlotMode::RemoteUi,
        "canvas" => PluginSlotMode::Canvas,
        "action" => PluginSlotMode::Action,
        _ => PluginSlotMode::Declarative,
    }
}
