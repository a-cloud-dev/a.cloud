use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct OutgoingServerView {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub has_password: bool,
    pub sender: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SaveOutgoingServerRequest {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: Option<String>,
    pub sender: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct TestOutgoingServerRequest {
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct OutgoingTestView {
    pub ok: bool,
    pub message: String,
}

pub fn export_outgoing_types(config: &Config) -> Result<(), ExportError> {
    OutgoingServerView::export_all(config)?;
    SaveOutgoingServerRequest::export_all(config)?;
    TestOutgoingServerRequest::export_all(config)?;
    OutgoingTestView::export_all(config)?;
    Ok(())
}
