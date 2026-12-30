mod apps;
mod reach;
mod session;
mod store;

pub use apps::leave_app;
pub use reach::{inside, inside_of, roots};
pub use store::NewAgentToken;

use sqlx::PgPool;

use std::sync::Arc;

use crate::Homes;

pub const READ: i32 = 1;
pub const WRITE: i32 = 2;
pub const MAX_DAYS: i64 = 365;
pub const CALLS_PER_MINUTE: i32 = 120;
const SECRET_PREFIX: &str = "acm_";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentFolder {
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentApp {
    pub plugin: String,
    pub may_write: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentToken {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub scopes: i32,
    pub folders: Vec<AgentFolder>,
    pub apps: Vec<AgentApp>,
    pub created_at: i64,
    pub expires_at: i64,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentSession {
    pub token_id: i64,
    pub user_id: i64,
    pub name: String,
    pub scopes: i32,
}

impl AgentSession {
    pub const fn can(&self, scope: i32) -> bool {
        self.scopes & scope == scope
    }
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct AgentCall {
    pub id: i64,
    pub agent_name: String,
    pub tool: String,
    pub summary: String,
    pub outcome: String,
    pub created_at: i64,
}

#[derive(Clone)]
pub struct Agents {
    db: PgPool,
    homes: Arc<dyn Homes>,
}

impl Agents {
    pub fn new(db: PgPool, homes: Arc<dyn Homes>) -> Self {
        Self { db, homes }
    }
}
