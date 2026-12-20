pub mod design_gate;
mod docs;
mod hub;
mod limits;
mod locks;
mod log;
mod presence;

use std::sync::Arc;

use serde_json::Value;
use sqlx::PgPool;
use tokio::sync::OnceCell;

use crate::files::{Entry, Files};
use crate::iam::catalogue::{OFFICE_EDIT, OFFICE_VIEW};
use crate::iam::{Iam, Kind, Resource};
use crate::{Error, Result};

pub use docs::{Checkpointing, DocState};
pub use hub::{Signal, Subscription, announce_permissions};
pub use limits::{Limits, StreamGuard};
pub use locks::Lock;
pub use log::{NewOp, Op, Since, Submit, Submitted};
pub use presence::{Member, color_of};

pub const NOTIFY_CHANNEL: &str = "editing";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    View,
    Edit,
}

impl Role {
    pub const fn of(can_edit: bool) -> Self {
        if can_edit { Self::Edit } else { Self::View }
    }

    pub const fn can_edit(self) -> bool {
        matches!(self, Self::Edit)
    }
}

pub struct Access {
    pub entry: Entry,
    pub role: Role,
}

#[derive(Clone)]
pub struct Editing {
    db: PgPool,
    files: Files,
    iam: Iam,
    limits: Limits,
    hub: Arc<OnceCell<hub::Hub>>,
    buckets: limits::Buckets,
}

impl Editing {
    pub fn new(db: PgPool, files: Files, iam: Iam) -> Self {
        Self {
            db,
            files,
            iam,
            limits: Limits::default(),
            hub: Arc::default(),
            buckets: limits::Buckets::default(),
        }
    }

    #[must_use]
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    pub const fn limits(&self) -> &Limits {
        &self.limits
    }

    pub async fn access(&self, user_id: i64, file_id: i64) -> Result<Access> {
        let entry = self.files.find(user_id, file_id).await?;
        if entry.node.is_dir || entry.node.trashed_at.is_some() {
            return Err(Error::NotFound);
        }
        let node = Resource {
            kind: Kind::Node,
            id: entry.node.id,
        };
        self.iam.require(user_id, OFFICE_VIEW, node).await?;
        let can_edit = self.iam.decide(user_id, OFFICE_EDIT, node).await?.allowed;
        let role = Role::of(can_edit);
        Ok(Access { entry, role })
    }

    pub async fn require_edit(&self, user_id: i64, file_id: i64) -> Result<Access> {
        let access = self.access(user_id, file_id).await?;
        if !access.role.can_edit() {
            return Err(Error::Forbidden);
        }
        Ok(access)
    }
}

pub fn params_depth(value: &Value) -> usize {
    match value {
        Value::Array(items) => 1 + items.iter().map(params_depth).max().unwrap_or(0),
        Value::Object(map) => 1 + map.values().map(params_depth).max().unwrap_or(0),
        _ => 0,
    }
}
