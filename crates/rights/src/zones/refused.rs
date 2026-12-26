use acloud_base::{Error, Result};
use ipnet::IpNet;
use sqlx::PgConnection;

use super::parse_cidr;

pub(super) const KEY: &str = "network.refused";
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

pub(super) fn stored(ranges: &[String]) -> Result<String> {
    if ranges.len() > MOST {
        return Err(Error::invalid("refused", "too many networks"));
    }
    let mut parsed = Vec::with_capacity(ranges.len());
    for range in ranges {
        let found = parse_cidr(range)
            .ok_or_else(|| Error::invalid("refused", "invalid CIDR or IP address"))?;
        parsed.push(found.trunc().to_string());
    }
    Ok(parsed.join(" "))
}
