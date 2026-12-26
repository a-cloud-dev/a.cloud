use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct NotificationItem {
    pub id: String,
    pub app: String,
    pub kind: String,
    pub title: String,
    pub href: Option<String>,
    pub details: BTreeMap<String, String>,
    #[ts(type = "number")]
    pub at: i64,
    pub read: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct NotificationFeed {
    #[ts(type = "number")]
    pub unread: i64,
    pub items: Vec<NotificationItem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ReadNotificationsRequest {
    pub id: Option<String>,
    pub app: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct NotificationPreference {
    pub app: String,
    pub enabled: bool,
}
