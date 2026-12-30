mod admin;
pub(crate) mod wire;

pub(crate) use admin::is_server_name;
pub use admin::{allow_on, approve_on, approved, remove_on};

use sqlx::PgPool;

use acloud_rights::{Call as Invocation, Result as CapabilityResult};

const ENTRIES: &str = "SELECT v.need, v.host, v.port, v.in_network, v.ca FROM plugin_servers v
    JOIN plugin_component_live_members m ON m.plugin_id = v.plugin_id
    JOIN plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
      AND g.capability = 'acloud:platform/servers' AND g.resource = ''
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND v.tenant = $5 AND coalesce(m.manifest_json -> 'servers' ? v.need, false)
    ORDER BY v.created_at, v.host, v.port";

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ApprovedServer {
    pub need: String,
    pub host: String,
    pub port: i32,
    pub in_network: bool,
    pub ca: Option<String>,
}

impl ApprovedServer {
    pub fn authority(&self) -> String {
        match self.port {
            443 => self.host.clone(),
            port => format!("{}:{port}", self.host),
        }
    }
}

#[derive(Clone)]
pub struct Servers {
    db: PgPool,
}

impl Servers {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn of(&self, by: &Invocation) -> CapabilityResult<Vec<ApprovedServer>> {
        Ok(sqlx::query_as(ENTRIES)
            .bind(&by.scope)
            .bind(by.generation)
            .bind(&by.plugin)
            .bind(&by.digest)
            .bind(&by.tenant)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn at(
        &self,
        by: &Invocation,
        host: &str,
        port: u16,
    ) -> CapabilityResult<Option<ApprovedServer>> {
        let entries = self.of(by).await?;
        Ok(entries
            .into_iter()
            .find(|entry| entry.host == host && entry.port == i32::from(port)))
    }
}
