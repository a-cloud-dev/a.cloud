use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CallJoin {
    pub url: String,
    pub token: String,
    pub identity: String,
    pub room: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CallTicket {
    pub ticket: String,
}

pub fn export_call_types(config: &Config) -> Result<(), ExportError> {
    CallTicket::export_all(config)?;
    CallJoin::export_all(config)?;
    Ok(())
}
