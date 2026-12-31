use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Grantee, Member, Noted, Resource, ResourceShare, RoomGuard};
use crate::audit::app_event;
use crate::{Call, Error, Result};

const MAX_PENDING_ROWS: usize = 500;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Change {
    pub resources: Vec<Touched>,
    pub audit: Vec<Value>,
    pub met: Vec<i64>,
    pub directory: bool,
    pub told: Option<Claim>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Claim {
    pub scope: String,
    pub event: String,
}

#[derive(Debug)]
pub enum Gone {
    HandOver { to: i64 },
    LetGo,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Touched {
    pub kind: String,
    pub id: String,
    pub before: Value,
    pub after: Value,
    pub guard: Option<Value>,
    pub mine: Vec<String>,
    pub left: Option<i64>,
}

#[derive(Debug)]
pub enum Shared {
    Nothing,
    One(ResourceShare),
    Many(Vec<ResourceShare>),
}

#[derive(Debug)]
pub enum Write {
    Register {
        kind: String,
        id: String,
    },
    RegisterShared {
        kind: String,
        id: String,
        members: Vec<Member>,
    },
    Transfer {
        kind: String,
        id: String,
        owner: i64,
    },
    Unregister {
        kind: String,
        id: String,
    },
    Share {
        kind: String,
        id: String,
        grantee: Grantee,
        actions: Vec<String>,
    },
    ShareMany {
        kind: String,
        id: String,
        members: Vec<Member>,
    },
    Revoke {
        share: i64,
    },
    Guard {
        kind: String,
        id: String,
        guard: RoomGuard,
    },
}

impl Write {
    pub(super) fn named(&self) -> Vec<i64> {
        let user = |grantee: &Grantee| match grantee {
            Grantee::User(person) => Some(*person),
            Grantee::Group(_) | Grantee::Everyone => None,
        };
        match self {
            Self::RegisterShared { members, .. } | Self::ShareMany { members, .. } => members
                .iter()
                .filter_map(|member| user(&member.grantee))
                .collect(),
            Self::Share { grantee, .. } => user(grantee).into_iter().collect(),
            Self::Transfer { owner, .. } => vec![*owner],
            _ => Vec::new(),
        }
    }
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.resources.is_empty()
    }

    pub fn note(&mut self, invocation: &Call, done: Noted) {
        let event = app_event(done.user, done.action, &invocation.plugin, done.details);
        self.audit.push(acloud_base::audit::columns(&event));
    }

    pub(super) fn find(&self, resource: &Resource) -> Option<&Touched> {
        self.resources
            .iter()
            .find(|one| one.kind == resource.kind && one.id == resource.id)
    }

    pub(super) fn with(&self, touched: Touched) -> Result<Self> {
        let mut next = self.clone();
        next.resources
            .retain(|one| (&one.kind, &one.id) != (&touched.kind, &touched.id));
        next.resources.push(touched);
        if next.rows() > MAX_PENDING_ROWS {
            return Err(Error::Limit(
                "one transaction changes too many rights".into(),
            ));
        }
        Ok(next)
    }

    pub(super) fn name(&mut self, people: Vec<i64>) {
        self.met.extend(people);
        self.met.sort_unstable();
        self.met.dedup();
    }

    fn rows(&self) -> usize {
        let shares = |one: &Touched| one.after["shares"].as_array().map_or(0, Vec::len);
        self.resources.iter().map(|one| 1 + shares(one)).sum()
    }

    pub(super) fn without_trail(&self) -> Self {
        Self {
            audit: Vec::new(),
            ..self.clone()
        }
    }
}

impl Touched {
    pub(super) fn note_guard(&mut self, write: &Write) {
        match write {
            Write::Guard { guard, .. } => self.guard = serde_json::to_value(guard).ok(),
            Write::Unregister { .. } => self.guard = None,
            _ => {}
        }
    }
}
