use serde::{Deserialize, Serialize};

use super::{Outgoing, parse_address};
use crate::{Error, Result};

const KEY: &str = "outgoing.server";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutgoingServer {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password_sealed: Option<String>,
    pub sender: String,
}

impl Outgoing {
    pub async fn server(&self) -> Result<Option<OutgoingServer>> {
        let stored: Option<String> =
            sqlx::query_scalar("SELECT value FROM settings WHERE key = $1")
                .bind(KEY)
                .fetch_optional(&self.db)
                .await?;
        Ok(stored.and_then(|text| serde_json::from_str(&text).ok()))
    }

    pub async fn set_server(&self, server: &OutgoingServer) -> Result<()> {
        parse_address(&server.sender)?;
        let text = serde_json::to_string(server)
            .map_err(|error| Error::invalid("host", error.to_string()))?;
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES ($1, $2) \
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        )
        .bind(KEY)
        .bind(text)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn clear_server(&self) -> Result<()> {
        sqlx::query("DELETE FROM settings WHERE key = $1")
            .bind(KEY)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
