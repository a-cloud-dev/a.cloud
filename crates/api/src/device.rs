use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "api.ts")]
pub struct DeviceStoresRequest {
    pub sign_ins: Vec<String>,
    pub apps: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "api.ts")]
pub enum DeviceStoreReach {
    Open,
    Off,
    Gone,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct DeviceStoreApp {
    pub reach: DeviceStoreReach,
    #[ts(type = "number | null")]
    pub installed: Option<i64>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "api.ts")]
pub struct DeviceSignIn {
    #[ts(type = "number")]
    pub person: i64,
    pub mark: String,
    #[ts(type = "number")]
    pub kept_until: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "api.ts")]
pub struct DeviceStoresView {
    #[ts(type = "number")]
    pub now: i64,
    pub sign_in: Option<DeviceSignIn>,
    pub standing: Vec<String>,
    pub apps: BTreeMap<String, DeviceStoreApp>,
}
