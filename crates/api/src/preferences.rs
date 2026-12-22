use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    pub theme: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ThemeRequest {
    pub theme: String,
}

pub fn export_preference_types(config: &Config) -> Result<(), ExportError> {
    Preferences::export_all(config)?;
    ThemeRequest::export_all(config)?;
    Ok(())
}
