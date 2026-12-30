use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::account::Usage;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct GroupView {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    #[ts(type = "number")]
    pub member_count: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateGroupRequest {
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SetMembersRequest {
    #[ts(type = "Array<number>")]
    pub user_ids: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminUser {
    #[ts(type = "number")]
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub email_confirmed: bool,
    pub is_admin: bool,
    pub is_disabled: bool,
    pub title: String,
    pub department: String,
    pub title_from: Option<String>,
    pub department_from: Option<String>,
    pub usage: Usage,
    #[ts(type = "number")]
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateUserRequest {
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub password: String,
    pub is_admin: bool,
    #[ts(type = "number | null")]
    pub quota_bytes: Option<i64>,
    pub title: Option<String>,
    pub department: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserRequest {
    pub display_name: String,
    pub email: Option<String>,
    pub is_admin: bool,
    pub is_disabled: bool,
    #[ts(type = "number | null")]
    pub quota_bytes: Option<i64>,
    pub title: Option<String>,
    pub department: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SuspensionRequest {
    pub is_suspended: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ResetPasswordRequest {
    pub password: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SystemStats {
    #[ts(type = "number")]
    pub users: i64,
    #[ts(type = "number")]
    pub files: i64,
    #[ts(type = "number")]
    pub stored_bytes: i64,
    #[ts(type = "number")]
    pub admins: i64,
    #[ts(type = "number")]
    pub groups: i64,
    #[ts(type = "number")]
    pub team_folders: i64,
    #[ts(type = "number")]
    pub sessions: i64,
    #[ts(type = "number")]
    pub providers: i64,
    #[ts(type = "number")]
    pub events_today: i64,
    #[ts(type = "number")]
    pub failures_today: i64,
    pub version: String,
}
