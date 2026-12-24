use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use super::super::Plugins;
use super::claims::ServedPath;

const PATHS: &str = include_str!("../../../sql/plugins/served_paths.sql");
const COMPLIANCE: &str = include_str!("../../../sql/plugins/compliance_words.sql");
const TRUSTED_FOR: Duration = Duration::from_secs(3);

#[derive(Debug, Default)]
pub struct ServedTable {
    pub paths: Vec<ServedPath>,
    pub compliance: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct Loaded {
    scope: String,
    at: Instant,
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
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .filter(|held| held.scope == scope && held.at.elapsed() < TRUSTED_FOR)
            .map(|held| held.table.clone());
        match held {
            Some(table) => Ok(table),
            None => self.fresh_served_table(scope).await,
        }
    }

    pub async fn fresh_served_table(&self, scope: &str) -> crate::Result<Arc<ServedTable>> {
        let at = Instant::now();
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
        *self.served.lock().unwrap_or_else(PoisonError::into_inner) = Some(Loaded {
            scope: scope.to_owned(),
            at,
            table: table.clone(),
        });
        Ok(table)
    }
}
