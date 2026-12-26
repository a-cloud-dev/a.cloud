use sqlx::PgPool;

use crate::declared::{self, PluginKind};
use acloud_base::Result;
use acloud_people::rules::Iam;

#[derive(Clone)]
pub struct AppRights {
    pub(crate) iam: Iam,
    pub(crate) db: PgPool,
}

impl AppRights {
    pub const fn new(db: PgPool, iam: Iam) -> Self {
        Self { iam, db }
    }

    pub async fn plugin_kinds(&self) -> Result<Vec<PluginKind>> {
        Ok(declared::active_kinds(&self.db).await?)
    }
}
