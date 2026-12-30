use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct InstanceInfo {
    pub name: String,
    pub language: String,
    #[ts(type = "number | null")]
    pub logo_version: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct InstanceSettingsView {
    pub name: String,
    pub language: String,
    pub start_page: String,
    pub links_enabled: bool,
    #[ts(type = "number")]
    pub link_expiry_days: i64,
    pub link_password_required: bool,
    pub nextcloud_clients: bool,
    pub own_position: bool,
    #[ts(type = "number | null")]
    pub logo_version: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UpdateInstanceSettings {
    pub name: String,
    pub language: String,
    pub start_page: String,
    pub links_enabled: bool,
    #[ts(type = "number")]
    pub link_expiry_days: i64,
    pub link_password_required: bool,
    pub nextcloud_clients: bool,
    pub own_position: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    pub time_zone: String,
    #[ts(type = "number | null")]
    pub avatar_version: Option<i64>,
    pub delete_with_password: bool,
    pub can_edit_identity: bool,
    pub can_edit_position: bool,
    pub title: String,
    pub department: String,
    pub title_from: Option<String>,
    pub department_from: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UpdateProfileRequest {
    pub display_name: String,
    pub email: Option<String>,
    pub time_zone: String,
    pub title: Option<String>,
    pub department: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct FirstTimeZoneRequest {
    pub time_zone: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct NotificationPreferenceRequest {
    pub app: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct DeleteAccountRequest {
    pub password: Option<String>,
    pub username: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub logo: Option<String>,
    pub apps: Vec<AppEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub href: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AboutView {
    pub version: String,
    pub source_url: String,
    pub apps: Vec<AppLicences>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AppLicences {
    pub name: String,
    pub href: String,
}
