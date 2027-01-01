use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WantedState {
    #[serde(default = "main_set")]
    pub set: String,
    #[serde(default)]
    pub sources: BTreeMap<String, WantedSource>,
    #[serde(default)]
    pub pools: BTreeMap<String, WantedPool>,
    #[serde(default)]
    pub apps: BTreeMap<String, WantedApp>,
    #[serde(default)]
    pub remove: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WantedSource {
    pub name: String,
    pub url: String,
    pub public_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WantedPool {
    pub servers: u32,
}

fn main_set() -> String {
    "main".to_owned()
}

const fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WantedApp {
    pub version: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub connections: Vec<String>,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default)]
    #[ts(type = "Record<string, unknown>")]
    pub settings: BTreeMap<String, Value>,
    #[serde(default)]
    pub secrets: BTreeMap<String, WantedSecret>,
    #[serde(default)]
    pub servers: Vec<WantedServer>,
    #[serde(default)]
    pub pool: Option<String>,
    #[serde(default)]
    pub most: Option<u8>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WantedSecret {
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub host: String,
}

impl std::fmt::Debug for WantedSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "WantedSecret(.., {})", self.host)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WantedServer {
    pub need: String,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub in_network: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum PlannedAction {
    Install,
    Update,
    Change,
    Remove,
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PlannedChange {
    pub mark: PlannedMark,
    pub part: PlannedPart,
    pub name: String,
    pub says: String,
    pub widens: bool,
}

impl PlannedChange {
    pub fn new(
        (mark, part): (PlannedMark, PlannedPart),
        name: impl Into<String>,
        says: impl Into<String>,
    ) -> Self {
        Self {
            mark,
            part,
            name: name.into(),
            says: says.into(),
            widens: false,
        }
    }

    #[must_use]
    pub fn widening(self, widens: bool) -> Self {
        Self { widens, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum PlannedMark {
    Add,
    Change,
    Remove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "snake_case")]
pub enum PlannedPart {
    Permission,
    Connection,
    Event,
    Server,
    Secret,
    Setting,
    Itself,
    Switch,
    Pool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PlannedSource {
    pub id: String,
    pub mark: PlannedMark,
    pub url: String,
    pub public_key: String,
    pub is_newly_trusted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PlannedPool {
    pub pool: String,
    pub mark: Option<PlannedMark>,
    pub from: Option<u32>,
    pub to: Option<u32>,
    pub running: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PlannedApp {
    pub app: String,
    pub name: String,
    pub source: Option<String>,
    pub action: PlannedAction,
    pub from: Option<String>,
    pub to: Option<String>,
    pub digest: Option<String>,
    pub changes: Vec<PlannedChange>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ManagePlanView {
    pub version: u8,
    pub seen: String,
    #[ts(type = "number")]
    pub revision: i64,
    pub is_changing: bool,
    pub sources: Vec<PlannedSource>,
    #[serde(default)]
    pub pools: Vec<PlannedPool>,
    pub apps: Vec<PlannedApp>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManagePlanRequest {
    pub wanted: WantedState,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManageApplyRequest {
    pub seen: String,
    pub wanted: WantedState,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManageAdoptRequest {
    pub set: String,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub pools: Vec<String>,
    #[serde(default)]
    pub apps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ManageProblem {
    pub code: String,
    pub sentence: String,
    #[serde(default)]
    pub parts: BTreeMap<String, String>,
    #[serde(default)]
    pub problems: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct OfferedSetting {
    pub name: String,
    pub kind: String,
    #[ts(type = "unknown")]
    pub default: Value,
    pub required: bool,
    pub meaning: String,
    pub is_secret: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct OfferedSettings {
    pub app: String,
    pub version: String,
    pub settings: Vec<OfferedSetting>,
}
