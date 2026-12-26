use acloud_base::{Db, set_settings, settings};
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
        let mut conn = self.db.acquire().await?;
        let stored = settings(&mut conn, &[KEY]).await?;
        Ok(stored
            .get(KEY)
            .and_then(|text| serde_json::from_str(text).ok()))
    }

    pub async fn set_server(&self, server: &OutgoingServer) -> Result<()> {
        parse_address(&server.sender)?;
        let text = serde_json::to_string(server)
            .map_err(|error| Error::invalid("host", error.to_string()))?;
        self.store(Some(&text)).await
    }

    pub async fn clear_server(&self) -> Result<()> {
        self.store(None).await
    }

    async fn store(&self, text: Option<&str>) -> Result<()> {
        let mut tx = Db::new(self.db.clone()).begin();
        set_settings(&mut tx, &[(KEY, text)]).await?;
        tx.commit().await
    }
}
