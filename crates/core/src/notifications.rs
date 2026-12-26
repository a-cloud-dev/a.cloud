use acloud_base::Db;
use acloud_base::notices::{mute, muted};
use sqlx::PgPool;

use crate::{Error, Result};

const BUILT_IN: [&str; 1] = ["files"];
const PLUGINS: &str = include_str!("../sql/plugins/notifying.sql");

#[derive(Clone)]
pub struct Notifications {
    db: PgPool,
}

impl Notifications {
    pub(crate) const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn enabled_apps(&self, user_id: i64) -> Result<Vec<(String, bool)>> {
        let muted = muted(&mut *self.db.acquire().await?, user_id).await?;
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
        let mut tx = Db::new(self.db.clone()).begin();
        mute(&mut tx, user_id, app, !enabled).await?;
        tx.commit().await
    }
}
