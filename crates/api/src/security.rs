use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SessionUsageView {
    #[ts(type = "number")]
    pub id: i64,
    pub display_name: String,
    #[ts(type = "number")]
    pub sessions: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct TokenUsageView {
    #[ts(type = "number")]
    pub id: i64,
    pub display_name: String,
    #[ts(type = "number")]
    pub app_passwords: i64,
    #[ts(type = "number")]
    pub agent_tokens: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AdminSecurityOverview {
    #[ts(type = "number")]
    pub password_min_length: i64,
    #[ts(type = "number")]
    pub total_sessions: i64,
    pub session_users: Vec<SessionUsageView>,
    pub token_users: Vec<TokenUsageView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PasswordPolicyRequest {
    #[ts(type = "number")]
    pub min_length: i64,
}
