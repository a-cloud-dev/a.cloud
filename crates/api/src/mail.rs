use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct MailDomainView {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub is_enabled: bool,
    pub dkim_selector: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateMailDomainRequest {
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UpdateMailDomainRequest {
    pub is_enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct MailDnsRecordView {
    pub purpose: String,
    pub name: String,
    pub kind: String,
    pub value: String,
    #[ts(type = "number | null")]
    pub priority: Option<u16>,
    #[ts(type = "number | null")]
    pub keep_until: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct MailDomainSetup {
    pub domain: MailDomainView,
    pub records: Vec<MailDnsRecordView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum MailRecordState {
    Found,
    Missing,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct MailDnsCheckView {
    pub record: MailDnsRecordView,
    pub state: MailRecordState,
}

pub fn export_mail_types(config: &Config) -> Result<(), ExportError> {
    MailDomainView::export_all(config)?;
    CreateMailDomainRequest::export_all(config)?;
    UpdateMailDomainRequest::export_all(config)?;
    MailDnsRecordView::export_all(config)?;
    MailDomainSetup::export_all(config)?;
    MailRecordState::export_all(config)?;
    MailDnsCheckView::export_all(config)?;
    crate::mail_admin::export_mail_admin_types(config)?;
    Ok(())
}
