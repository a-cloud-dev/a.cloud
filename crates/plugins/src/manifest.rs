use std::collections::BTreeMap;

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
pub struct EditorContribution {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub mime_types: Vec<String>,
    #[serde(default = "default_editor_mode")]
    pub mode: String,
    #[serde(default)]
    pub entry: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
}

fn default_editor_mode() -> String {
    "canvas".to_owned()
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
    pub editors: Vec<EditorContribution>,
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

    #[cfg(feature = "component-preview")]
    pub(crate) fn parse_component_toml(raw: &str) -> Result<Self> {
        let table = raw
            .parse::<toml::Table>()
            .map_err(|error| PluginError::InvalidManifest(error.to_string()))?;
        if !matches!(table.get("entry"), Some(toml::Value::String(_))) {
            return Err(PluginError::InvalidManifest(
                "component runtime requires an explicit entry".to_owned(),
            ));
        }
        let manifest: Self = toml::Value::Table(table)
            .try_into()
            .map_err(|error: toml::de::Error| PluginError::InvalidManifest(error.to_string()))?;
        manifest.validate_for_runtime(true)?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<()> {
        self.validate_for_runtime(false)
    }

    fn validate_for_runtime(&self, component_admission: bool) -> Result<()> {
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
        let runtime_supported = if component_admission {
            self.runtime == "component" && self.http_endpoint.is_none()
        } else {
            matches!(self.runtime.as_str(), "wasm" | "http" | "builtin")
        };
        if !runtime_supported {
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

pub fn valid_plugin_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
}
