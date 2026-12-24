use ipnet::IpNet;
use sqlx::PgConnection;
use std::sync::Arc;

use super::{Access, ZoneSnapshot, parse_cidr};
use crate::error::{Error, Result};
use crate::events::CHANNEL_ACCESS_CHANGED;

const KEY: &str = "network.refused";
const MOST: usize = 64;

pub(super) async fn load(connection: &mut PgConnection) -> Result<Vec<IpNet>> {
    let stored: Option<String> = sqlx::query_scalar("SELECT value FROM settings WHERE key = $1")
        .bind(KEY)
        .fetch_optional(connection)
        .await?;
    let stored = stored.unwrap_or_default();
    let unreadable = || Error::invalid("refused", "the stored networks cannot be read");
    stored
        .split_whitespace()
        .map(|range| parse_cidr(range).ok_or_else(unreadable))
        .collect()
}

impl Access {
    pub async fn save_refused(&self, ranges: &[String]) -> Result<Arc<ZoneSnapshot>> {
        if ranges.len() > MOST {
            return Err(Error::invalid("refused", "too many networks"));
        }
        let mut parsed = Vec::with_capacity(ranges.len());
        for range in ranges {
            let found = parse_cidr(range).ok_or_else(|| {
                Error::invalid("refused", format!("invalid CIDR or IP address: {range}"))
            })?;
            parsed.push(found.trunc().to_string());
        }
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES ($1, $2) \
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        )
        .bind(KEY)
        .bind(parsed.join(" "))
        .execute(&self.db)
        .await?;
        self.invalidate();
        let _ = self.events.publish(CHANNEL_ACCESS_CHANGED, "refused").await;
        self.snapshot().await
    }
}
