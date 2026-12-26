use std::collections::HashMap;

use sqlx::PgPool;

use crate::Result;

pub(crate) const MAX_DAYS: i64 = 36_500;

#[derive(Clone)]
pub struct Settings {
    db: PgPool,
}

impl Settings {
    pub(crate) const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(
            sqlx::query_scalar("SELECT value FROM settings WHERE key = $1")
                .bind(key)
                .fetch_optional(&self.db)
                .await?,
        )
    }

    pub async fn get_all(&self, keys: &[&str]) -> Result<HashMap<String, String>> {
        let found: Vec<(String, String)> =
            sqlx::query_as("SELECT key, value FROM settings WHERE key = ANY($1)")
                .bind(keys)
                .fetch_all(&self.db)
                .await?;
        Ok(found.into_iter().collect())
    }

    pub async fn insert_if_absent(&self, key: &str, value: &str) -> Result<String> {
        Ok(sqlx::query_scalar(
            "INSERT INTO settings (key, value) VALUES ($1, $2) \
             ON CONFLICT (key) DO UPDATE SET key = settings.key RETURNING value",
        )
        .bind(key)
        .bind(value)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn get_days(&self, key: &str, default: i64) -> Result<i64> {
        let stored = self.get(key).await?;
        Ok(stored.map_or(default, |text| {
            let days = text.trim().parse::<i64>().ok();
            days.filter(|days| (1..=MAX_DAYS).contains(days))
                .unwrap_or(MAX_DAYS)
        }))
    }

    pub async fn set(&self, key: &str, value: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES ($1, $2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        )
        .bind(key)
        .bind(value)
        .execute(&self.db)
        .await?;
        Ok(())
    }
}

pub(crate) fn link_expiry_days(stored: Option<&str>) -> i64 {
    stored.map_or(0, |text| {
        let days = text.parse::<i64>().ok();
        days.filter(|days| (0..=3650).contains(days)).unwrap_or(1)
    })
}

pub(crate) fn link_needs_password(stored: Option<&str>) -> bool {
    stored.is_some_and(|text| text != "false")
}

pub(crate) fn links_are_enabled(stored: Option<&str>) -> bool {
    stored.is_none_or(|text| text == "true")
}
