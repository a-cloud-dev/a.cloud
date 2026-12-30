use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SsoButton {
    pub slug: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct LoginOptions {
    pub sso: Vec<SsoButton>,
    pub sso_only: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct IdentityView {
    #[ts(type = "number")]
    pub id: i64,
    pub provider: String,
    pub email: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub last_login_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SecurityOverview {
    pub has_password: bool,
    pub two_factor_policy: String,
    pub must_enroll: bool,
    pub totp_enabled: bool,
    #[ts(type = "number")]
    pub recovery_remaining: i64,
    pub passkeys: Vec<PasskeyView>,
    pub notices: Vec<NoticeView>,
    pub identities: Vec<IdentityView>,
    pub linkable: Vec<SsoButton>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SsoConfirmView {
    pub provider: String,
    pub email: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    #[ts(type = "number")]
    pub id: i64,
    pub slug: String,
    pub label: String,
    pub issuer: String,
    pub client_id: String,
    pub has_secret: bool,
    pub scopes: String,
    pub is_enabled: bool,
    pub auto_create: bool,
    pub link_by_verified_email: bool,
    pub allowed_domains: Vec<String>,
    pub allowed_groups: Vec<String>,
    pub claim_username: String,
    pub claim_display_name: String,
    pub claim_email: String,
    pub claim_quota: Option<String>,
    pub claim_groups: Option<String>,
    pub claim_admin: Option<String>,
    pub claim_title: Option<String>,
    pub claim_department: Option<String>,
    pub admin_values: Vec<String>,
    pub sync_groups: bool,
    pub provider_handles_second_factor: bool,
    pub callback_url: String,
    pub backchannel_logout_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ProviderRequest {
    pub slug: String,
    pub label: String,
    pub issuer: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    pub clear_secret: bool,
    pub scopes: String,
    pub is_enabled: bool,
    pub auto_create: bool,
    pub link_by_verified_email: bool,
    pub allowed_domains: Vec<String>,
    pub allowed_groups: Vec<String>,
    pub claim_username: String,
    pub claim_display_name: String,
    pub claim_email: String,
    pub claim_quota: Option<String>,
    pub claim_groups: Option<String>,
    pub claim_admin: Option<String>,
    pub claim_title: Option<String>,
    pub claim_department: Option<String>,
    pub admin_values: Vec<String>,
    pub sync_groups: bool,
    pub provider_handles_second_factor: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SsoSettings {
    pub sso_only: bool,
    pub two_factor_policy: String,
    pub allow_private_networks: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PasskeyView {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub last_used_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ChallengeView {
    pub has_totp: bool,
    pub has_passkey: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct TotpSetup {
    pub secret: String,
    pub otpauth_url: String,
    pub qr_data_uri: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct CodeRequest {
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct RecoveryCodes {
    pub codes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ConfirmationRequest {
    pub current_password: Option<String>,
    pub code: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct PasskeyLoginRequest {
    pub login: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct EnrolledUser {
    #[ts(type = "number")]
    pub id: i64,
    pub username: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts", type = "Record<string, unknown>")]
pub struct PasskeyAssertion;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts", type = "Record<string, unknown>")]
pub struct PasskeyAttestation;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts", type = "Record<string, unknown>")]
pub struct PasskeyRequestOptions;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts", type = "Record<string, unknown>")]
pub struct PasskeyCreationOptions;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    #[ts(type = "number")]
    pub id: i64,
    pub device: String,
    pub ip: String,
    pub method: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub last_seen_at: i64,
    pub is_current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ConnectedAppView {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub last_used_at: Option<i64>,
    pub last_ip: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct NoticeView {
    #[ts(type = "number")]
    pub id: i64,
    pub kind: String,
    pub details: std::collections::BTreeMap<String, String>,
    pub message: String,
    #[ts(type = "number")]
    pub created_at: i64,
    pub is_read: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AuditEventView {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub at: i64,
    pub actor: String,
    pub action: String,
    pub outcome: String,
    pub object_type: String,
    pub object_id: String,
    pub object_label: String,
    pub ip: String,
    pub user_agent: String,
    pub details: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PasskeyRegistration {
    pub name: String,
    pub credential: PasskeyAttestation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AuditPage {
    pub events: Vec<AuditEventView>,
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct AuditSettings {
    #[ts(type = "number")]
    pub retention_days: i64,
}
