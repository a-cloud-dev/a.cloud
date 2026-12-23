use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PluginMail {
    #[ts(type = "unknown")]
    pub blocks: serde_json::Value,
    pub remote_pictures: u32,
    pub shows_pictures: bool,
    pub sender: String,
    pub is_cut: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct MailPictureConsent {
    pub for_sender: bool,
}

pub fn export_mail_view_types(config: &Config) -> Result<(), ExportError> {
    PluginMail::export_all(config)?;
    MailPictureConsent::export_all(config)
}
