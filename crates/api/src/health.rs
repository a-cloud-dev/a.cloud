use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum HealthStatus {
    Ok,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct HealthFact {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckView {
    pub id: String,
    pub status: HealthStatus,
    pub facts: Vec<HealthFact>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StorageUserView {
    #[ts(type = "number")]
    pub id: i64,
    pub username: String,
    pub display_name: String,
    #[ts(type = "number")]
    pub used: i64,
    #[ts(type = "number")]
    pub trashed: i64,
    #[ts(type = "number | null")]
    pub quota: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct StorageSummaryView {
    #[ts(type = "number")]
    pub used: i64,
    #[ts(type = "number")]
    pub trashed: i64,
    #[ts(type = "number | null")]
    pub disk_free: Option<i64>,
    #[ts(type = "number | null")]
    pub disk_total: Option<i64>,
    pub top: Vec<StorageUserView>,
    pub near_quota: Vec<StorageUserView>,
}
