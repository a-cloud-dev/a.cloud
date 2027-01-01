use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::store::{
    StoreCardView, StoreConnectionView, StorePermissionView, StoreSubscriptionView, StoreTurnedOff,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminAppVersionView {
    pub digest: String,
    pub version: String,
    pub is_current: bool,
    pub unusable: Option<AppVersionFault>,
    pub blocked_by: Vec<String>,
    pub permissions: Vec<StorePermissionView>,
    pub connections: Vec<StoreConnectionView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum AppVersionFault {
    Damaged,
    Missing,
    NeedsApp,
    SeveralApps,
    StillNeeded,
    Withdrawn,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminSecretView {
    pub name: String,
    pub label: String,
    pub sent_to: Option<String>,
    pub is_signing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminKeyView {
    pub tenant: String,
    pub name: String,
    pub label: String,
    pub public: String,
    #[ts(type = "number")]
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminServerView {
    pub host: String,
    pub port: u16,
    pub in_network: bool,
    pub has_own_authority: bool,
    pub addresses: Vec<String>,
    pub reach: AdminServerReach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "kebab-case")]
pub enum AdminServerReach {
    Internet,
    OwnNetwork,
    Never,
    Unresolved,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminServerNeedView {
    pub name: String,
    pub why: String,
    pub many: bool,
    pub entries: Vec<AdminServerView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "lowercase")]
pub enum AdminSettingKind {
    Text,
    Number,
    Switch,
    Choice,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminSettingChoiceView {
    pub value: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminSettingView {
    pub name: String,
    pub label: String,
    pub hint: Option<String>,
    pub example: Option<String>,
    pub kind: AdminSettingKind,
    pub required: bool,
    pub is_missing: bool,
    #[ts(type = "string | number | boolean | null")]
    pub value: serde_json::Value,
    pub choices: Vec<AdminSettingChoiceView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AppWithdrawalView {
    pub version: String,
    pub reason: Option<String>,
    pub is_stopped: bool,
    pub is_overruled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AppAuthorQuestionView {
    pub source: String,
    pub old_key: String,
    pub new_key: String,
    pub is_declined: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppAuthorRequest {
    pub old_key: String,
    pub new_key: String,
    pub accepts: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminAppView {
    pub card: StoreCardView,
    pub publisher: String,
    pub source: Option<String>,
    pub author_question: Option<AppAuthorQuestionView>,
    pub installed_version: String,
    pub is_enabled: bool,
    pub withdrawn: Option<AppWithdrawalView>,
    pub permissions: Vec<StorePermissionView>,
    pub subscriptions: Vec<StoreSubscriptionView>,
    pub turned_off: Vec<StoreTurnedOff>,
    pub works_without: Vec<String>,
    pub versions: Vec<AdminAppVersionView>,
    pub secrets: Vec<AdminSecretView>,
    pub secret_hosts: Vec<String>,
    pub keys: Vec<AdminKeyView>,
    pub servers: Vec<AdminServerNeedView>,
    pub settings: Vec<AdminSettingView>,
    pub opens: Vec<crate::AdminOpenerView>,
    pub begins: Vec<crate::AdminBeginView>,
    pub reading: Option<crate::AdminReadingView>,
    pub management: crate::AppManagementView,
    #[ts(type = "number")]
    pub revision: i64,
}
