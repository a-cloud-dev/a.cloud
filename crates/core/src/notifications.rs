use std::collections::BTreeMap;

use sqlx::PgPool;
use sqlx::types::Json;

use crate::secret::unix_now;
use crate::{Error, Result};

const MAX_LIST: i64 = 100;
const BUILT_IN: [&str; 1] = ["files"];
const PLUGINS: &str = include_str!("../sql/plugins/notifying.sql");

#[derive(Clone, Debug)]
pub struct NewNotification<'a> {
    pub app: &'a str,
    pub kind: &'a str,
    pub title: &'a str,
    pub details: BTreeMap<String, String>,
    pub href: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Notification {
    pub id: i64,
    pub app: String,
    pub kind: String,
    pub title: String,
    pub details: Json<BTreeMap<String, String>>,
    pub href: Option<String>,
    pub created_at: i64,
    pub read_at: Option<i64>,
}

#[derive(Clone)]
pub struct Notifications {
    db: PgPool,
}

impl Notifications {
    pub(crate) const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn push(&self, user_id: i64, notification: NewNotification<'_>) -> Result<i64> {
        if notification
            .href
            .is_some_and(|href| !href.starts_with('/') || href.starts_with("//"))
        {
            return Err(Error::invalid("href", "must be a path of this server"));
        }
        let silenced = self.silenced_apps(user_id).await?;
        if silenced.iter().any(|app| app == notification.app) {
            return Ok(0);
        }
        Ok(sqlx::query_scalar(
            "INSERT INTO suite_notifications (user_id, app, kind, title, details, href, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        )
        .bind(user_id)
        .bind(notification.app)
        .bind(notification.kind)
        .bind(notification.title.chars().take(300).collect::<String>())
        .bind(Json(notification.details))
        .bind(notification.href)
        .bind(unix_now())
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn silenced_apps(&self, user_id: i64) -> Result<Vec<String>> {
        self.muted_apps(user_id).await
    }

    async fn muted_apps(&self, user_id: i64) -> Result<Vec<String>> {
        Ok(sqlx::query_scalar(
            "SELECT app FROM notification_preferences WHERE user_id = $1 AND NOT enabled",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn enabled_apps(&self, user_id: i64) -> Result<Vec<(String, bool)>> {
        let muted = self.muted_apps(user_id).await?;
        Ok(self
            .notifying_apps()
            .await?
            .into_iter()
            .map(|app| {
                let is_enabled = !muted.contains(&app);
                (app, is_enabled)
            })
            .collect())
    }

    async fn notifying_apps(&self) -> Result<Vec<String>> {
        let plugins: Vec<String> = sqlx::query_scalar(PLUGINS).fetch_all(&self.db).await?;
        Ok(BUILT_IN
            .into_iter()
            .map(str::to_owned)
            .chain(plugins)
            .collect())
    }

    pub async fn set_enabled(&self, user_id: i64, app: &str, enabled: bool) -> Result<()> {
        if !self.notifying_apps().await?.iter().any(|name| name == app) {
            return Err(Error::invalid("app", "unknown app"));
        }
        sqlx::query(
            "INSERT INTO notification_preferences (user_id, app, enabled) VALUES ($1, $2, $3)
             ON CONFLICT (user_id, app) DO UPDATE SET enabled = EXCLUDED.enabled",
        )
        .bind(user_id)
        .bind(app)
        .bind(enabled)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn list(
        &self,
        user_id: i64,
        limit: i64,
        language: Option<&str>,
    ) -> Result<Vec<Notification>> {
        Ok(sqlx::query_as(
            "SELECT id, app, kind, COALESCE(titles ->> COALESCE($3, \
                 (SELECT language FROM users WHERE users.id = $1)), title) AS title,
                 details, href, created_at, read_at
             FROM suite_notifications
             WHERE user_id = $1 ORDER BY id DESC LIMIT $2",
        )
        .bind(user_id)
        .bind(limit.clamp(1, MAX_LIST))
        .bind(language)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn unread(&self, user_id: i64) -> Result<i64> {
        Ok(sqlx::query_scalar(
            "SELECT count(*) FROM suite_notifications WHERE user_id = $1 AND read_at IS NULL",
        )
        .bind(user_id)
        .fetch_one(&self.db)
        .await?)
    }

    pub async fn mark_read(&self, user_id: i64, id: Option<i64>, app: Option<&str>) -> Result<()> {
        sqlx::query(
            "UPDATE suite_notifications SET read_at = $4
             WHERE user_id = $1 AND read_at IS NULL
               AND ($2::bigint IS NULL OR id = $2) AND ($3::text IS NULL OR app = $3)",
        )
        .bind(user_id)
        .bind(id)
        .bind(app)
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        Ok(())
    }
}
