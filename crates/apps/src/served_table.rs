use std::sync::Arc;

use acloud_base::rights::{Kept, Proof};
use serde_json::Value;
use sqlx::PgPool;

use super::claims::ServedPath;
use super::pages::{self, LivePage};

const PATHS: &str = include_str!("../sql/served_paths.sql");
const OPENERS: &str = include_str!("../sql/file_openers.sql");
const BEGINS: &str = include_str!("../sql/begins.sql");
const HAS_POSITIONS: &str = include_str!("../sql/has_positions.sql");
const COMPLIANCE: &str = include_str!("../sql/compliance_words.sql");

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LiveOpener {
    pub plugin_id: String,
    pub opens: Value,
    pub creates: Value,
    pub assets_digest: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LiveBegins {
    pub plugin_id: String,
    pub begins: Value,
    pub has_files: bool,
}

#[derive(Debug, Default)]
pub struct ServedTable {
    pub paths: Vec<ServedPath>,
    pub compliance: Vec<String>,
    pub pages: Vec<LivePage>,
    pub openers: Vec<LiveOpener>,
    pub begins: Vec<LiveBegins>,
    pub has_positions: bool,
}

#[derive(Debug)]
struct Loaded {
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

#[derive(Clone)]
pub struct Served {
    db: PgPool,
    served: Kept<Loaded>,
}

impl Served {
    #[must_use]
    pub fn new(db: PgPool, proof: Proof) -> Self {
        Self {
            db,
            served: Kept::under(proof),
        }
    }

    pub async fn table(&self, scope: &str) -> acloud_base::Result<Arc<ServedTable>> {
        let held = self
            .served
            .current()
            .filter(|held| held.scope == scope)
            .map(|held| held.table.clone());
        match held {
            Some(table) => Ok(table),
            None => self.fresh(scope).await,
        }
    }

    pub async fn fresh(&self, scope: &str) -> acloud_base::Result<Arc<ServedTable>> {
        let asked = self.served.moment();
        let mut c = self.db.acquire().await?;
        let table = Arc::new(ServedTable {
            paths: sqlx::query_as(PATHS).bind(scope).fetch_all(&mut *c).await?,
            compliance: sqlx::query_scalar(COMPLIANCE)
                .bind(scope)
                .fetch_all(&mut *c)
                .await?,
            pages: pages::list(&mut c, scope).await?,
            openers: sqlx::query_as(OPENERS)
                .bind(scope)
                .fetch_all(&mut *c)
                .await?,
            begins: sqlx::query_as(BEGINS)
                .bind(scope)
                .fetch_all(&mut *c)
                .await?,
            has_positions: sqlx::query_scalar(HAS_POSITIONS)
                .bind(scope)
                .fetch_one(&mut *c)
                .await?,
        });
        let loaded = Loaded {
            scope: scope.to_owned(),
            table: table.clone(),
        };
        self.served.keep(asked, &Arc::new(loaded));
        Ok(table)
    }
}
