use std::sync::Arc;

use super::super::Plugins;
use super::claims::ServedPath;

const PATHS: &str = include_str!("../../../sql/plugins/served_paths.sql");
const COMPLIANCE: &str = include_str!("../../../sql/plugins/compliance_words.sql");

#[derive(Debug, Default)]
pub struct ServedTable {
    pub paths: Vec<ServedPath>,
    pub compliance: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct Loaded {
    scope: String,
    table: Arc<ServedTable>,
}

impl ServedTable {
    #[must_use]
    pub fn find(&self, path: &str) -> Option<&ServedPath> {
        self.paths
            .iter()
            .filter(|served| {
                path.strip_prefix(&served.claim)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
            .max_by_key(|served| served.claim.len())
    }
}

impl Plugins {
    pub async fn served_table(&self, scope: &str) -> crate::Result<Arc<ServedTable>> {
        let held = self
            .served
            .current()
            .filter(|held| held.scope == scope)
            .map(|held| held.table.clone());
        match held {
            Some(table) => Ok(table),
            None => self.fresh_served_table(scope).await,
        }
    }

    pub async fn fresh_served_table(&self, scope: &str) -> crate::Result<Arc<ServedTable>> {
        let proven = self.served.proven();
        let table = Arc::new(ServedTable {
            paths: sqlx::query_as(PATHS)
                .bind(scope)
                .fetch_all(&self.db)
                .await?,
            compliance: sqlx::query_scalar(COMPLIANCE)
                .bind(scope)
                .fetch_all(&self.db)
                .await?,
        });
        let loaded = Loaded {
            scope: scope.to_owned(),
            table: table.clone(),
        };
        self.served.keep(proven, &Arc::new(loaded));
        Ok(table)
    }
}
