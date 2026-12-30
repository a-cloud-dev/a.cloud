use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AdminUser, AuditEventView, GroupView};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminSessionView {
    #[ts(type = "number")]
    pub id: i64,
    pub device: String,
    pub ip: String,
    pub method: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub last_seen_at: i64,
    pub is_sso: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UserFactorsView {
    pub totp: bool,
    #[ts(type = "number")]
    pub passkeys: i64,
    #[ts(type = "number")]
    pub recovery_remaining: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UserDetailView {
    pub user: AdminUser,
    pub groups: Vec<GroupView>,
    pub sessions: Vec<AdminSessionView>,
    pub factors: UserFactorsView,
    pub events: Vec<AuditEventView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UserFilterView {
    pub role: String,
    pub status: String,
    #[ts(type = "number | null")]
    pub group: Option<i64>,
    pub factor: String,
    pub department: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UserGroupsRequest {
    #[ts(type = "Array<number>")]
    pub group_ids: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ImportUsersRequest {
    pub csv: String,
    pub dry_run: bool,
    pub all_or_nothing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ImportProblemView {
    pub field: String,
    pub code: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ImportRowView {
    #[ts(type = "number")]
    pub line: i64,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub title: String,
    pub department: String,
    pub groups: Vec<String>,
    #[ts(type = "number | null")]
    pub quota_bytes: Option<i64>,
    pub problems: Vec<ImportProblemView>,
    pub created: bool,
    pub generated_password: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ImportUsersResult {
    pub rows: Vec<ImportRowView>,
    #[ts(type = "number")]
    pub created: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct InvitationView {
    #[ts(type = "number")]
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub groups: Vec<String>,
    #[ts(type = "number | null")]
    pub quota_bytes: Option<i64>,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub expires_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateInvitationRequest {
    pub email: String,
    pub display_name: String,
    #[ts(type = "Array<number>")]
    pub group_ids: Vec<i64>,
    #[ts(type = "number | null")]
    pub quota_bytes: Option<i64>,
    #[ts(type = "number")]
    pub valid_days: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreatedInvitation {
    pub invitation: InvitationView,
    pub link: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct InviteView {
    pub email: String,
    pub display_name: String,
    #[ts(type = "number")]
    pub expires_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct GroupUsageView {
    pub team_folders: Vec<String>,
    pub rules: Vec<GroupRuleRef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct GroupRuleRef {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub effect: String,
    pub enabled: bool,
}
