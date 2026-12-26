use sqlx::PgPool;

use super::{PluginKind, declared};
use crate::Result;
use crate::iam::Iam;

#[derive(Clone)]
pub struct AppRights {
    pub(crate) iam: Iam,
    pub(crate) db: PgPool,
}

impl AppRights {
    pub(crate) const fn new(db: PgPool, iam: Iam) -> Self {
        Self { iam, db }
    }

    pub async fn plugin_kinds(&self) -> Result<Vec<PluginKind>> {
        Ok(declared::active_kinds(&self.db).await?)
    }
}
