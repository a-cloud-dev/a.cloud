use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct Openers {
    pub apps: Vec<OpenerApp>,
    pub defaults: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct OpenerApp {
    pub id: String,
    pub name: String,
    pub logo: Option<String>,
    pub extensions: Vec<String>,
    pub types: Vec<String>,
    pub creates: Vec<OpenerCreate>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct OpenerCreate {
    pub extension: String,
    pub names: BTreeMap<String, String>,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct OpenFileRequest {
    pub app: String,
    pub always: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct NewFileRequest {
    pub app: String,
    pub extension: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct OpenerDefaultRequest {
    pub extension: String,
    pub app: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminOpenerRequest {
    pub extension: String,
    pub is_default: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminOpenerView {
    pub extension: String,
    pub is_default: bool,
}

pub fn export_opening_types(config: &Config) -> Result<(), ExportError> {
    Openers::export_all(config)?;
    OpenFileRequest::export_all(config)?;
    NewFileRequest::export_all(config)?;
    OpenerDefaultRequest::export_all(config)?;
    AdminOpenerRequest::export_all(config)?;
    AdminOpenerView::export_all(config)
}
