use std::collections::HashMap;

use sqlx::PgConnection;

use crate::{Result, Tx};

pub const MAX_DAYS: i64 = 36_500;

const WRITE: &str = "WITH asked AS (
        SELECT * FROM unnest($1::text[], $2::text[]) AS asked(key, value)
    ), cleared AS (
        DELETE FROM settings USING asked WHERE settings.key = asked.key AND asked.value IS NULL
    )
    INSERT INTO settings (key, value) SELECT key, value FROM asked WHERE value IS NOT NULL
    ON CONFLICT (key) DO UPDATE SET value = excluded.value";

pub async fn settings(c: &mut PgConnection, keys: &[&str]) -> Result<HashMap<String, String>> {
    let found: Vec<(String, String)> =
        sqlx::query_as("SELECT key, value FROM settings WHERE key = ANY($1)")
            .bind(keys)
            .fetch_all(c)
            .await?;
    Ok(found.into_iter().collect())
}

pub async fn set_settings(tx: &mut Tx, values: &[(&str, Option<&str>)]) -> Result<()> {
    let (keys, values): (Vec<&str>, Vec<Option<&str>>) = values.iter().copied().unzip();
    sqlx::query(WRITE)
        .bind(keys)
        .bind(values)
        .execute(tx.conn().await?)
        .await?;
    Ok(())
}

pub async fn first_setting(tx: &mut Tx, key: &str, value: &str) -> Result<String> {
    Ok(sqlx::query_scalar(
        "INSERT INTO settings (key, value) VALUES ($1, $2)
         ON CONFLICT (key) DO UPDATE SET key = settings.key RETURNING value",
    )
    .bind(key)
    .bind(value)
    .fetch_one(tx.conn().await?)
    .await?)
}

pub fn days(stored: Option<&str>, default: i64) -> i64 {
    stored.map_or(default, |text| {
        let days = text.trim().parse::<i64>().ok();
        days.filter(|days| (1..=MAX_DAYS).contains(days))
            .unwrap_or(MAX_DAYS)
    })
}
