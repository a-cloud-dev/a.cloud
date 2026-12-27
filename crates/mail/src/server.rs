use acloud_base::{Error, Result, Tx, set_settings, settings};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use crate::parse_address;

const KEY: &str = "outgoing.server";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password_sealed: Option<String>,
    pub sender: String,
}

pub async fn server(c: &mut PgConnection) -> Result<Option<Server>> {
    let stored = settings(c, &[KEY]).await?;
    Ok(stored
        .get(KEY)
        .and_then(|text| serde_json::from_str(text).ok()))
}

pub async fn set_server(tx: &mut Tx, server: &Server) -> Result<()> {
    parse_address(&server.sender)?;
    let text =
        serde_json::to_string(server).map_err(|error| Error::invalid("host", error.to_string()))?;
    set_settings(tx, &[(KEY, Some(&text))]).await
}

pub async fn clear_server(tx: &mut Tx) -> Result<()> {
    set_settings(tx, &[(KEY, None)]).await
}
