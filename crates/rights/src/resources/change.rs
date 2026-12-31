use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Grantee, Member, Noted, Resource, ResourceShare, RoomGuard};
use crate::audit::app_event;
use crate::{Call, Error, Result};

const MAX_CHANGED_ROWS: usize = 500;
const MAX_HELD_ROWS: usize = 10_000;
const MAX_WRITES: usize = 250;
const MAX_TRAIL: usize = 1_000;
const MAX_REPLAYED_ROWS: usize = 100_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Change {
    pub resources: Vec<Touched>,
    pub audit: Vec<Value>,
    pub met: Vec<i64>,
    pub directory: bool,
    pub told: Option<Claim>,
    pub asker: Option<i64>,
    pub scope: String,
    pub groups: Vec<i64>,
    pub rules: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    replay: Option<bool>,
    #[serde(skip)]
    spent: Arc<Spent>,
}

#[derive(Debug, Default)]
struct Spent {
    writes: AtomicUsize,
    replayed: AtomicUsize,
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

    pub(super) fn holding_share(&self, share: i64) -> Option<(&str, &str)> {
        let holds = |state: &Value| shares(state).iter().any(|one| one["id"] == share);
        self.resources
            .iter()
            .find(|one| holds(&one.before) || holds(&one.after))
            .map(|one| (one.kind.as_str(), one.id.as_str()))
    }

    pub(super) fn only(&self, kept: &[(&str, &str)]) -> Self {
        let is_kept = |one: &&Touched| kept.contains(&(one.kind.as_str(), one.id.as_str()));
        let resources = self.resources.iter().filter(is_kept).cloned().collect();
        self.beside(resources)
    }

    pub(super) fn all(&self) -> Result<Self> {
        let held = self.held();
        let spent = self.spent.replayed.fetch_add(held, Ordering::Relaxed);
        if spent + held > MAX_REPLAYED_ROWS {
            return Err(Error::Limit(
                "too many lists while rights wait: save first".into(),
            ));
        }
        Ok(self.beside(self.resources.clone()))
    }

    fn beside(&self, resources: Vec<Touched>) -> Self {
        Self {
            resources,
            audit: Vec::new(),
            met: self.met.clone(),
            directory: self.directory,
            told: self.told.clone(),
            asker: self.asker,
            scope: self.scope.clone(),
            groups: self.groups.clone(),
            rules: self.rules.clone(),
            replay: Some(true),
            spent: self.spent.clone(),
        }
    }

    pub(super) fn take(&self, write: &Write) -> Result<()> {
        let (trail, named) = match write {
            Write::ShareMany { members, .. } => (members.len(), members.len()),
            Write::RegisterShared { members, .. } => (1, members.len()),
            _ => (1, 1),
        };
        let is_too_much =
            self.audit.len() + trail > MAX_TRAIL || self.met.len() + named > MAX_TRAIL;
        let writes = self.spent.writes.fetch_add(1, Ordering::Relaxed);
        if is_too_much || writes >= MAX_WRITES {
            return Err(Error::Limit(format!(
                "one transaction takes at most {MAX_WRITES} changes of rights and \
                 {MAX_TRAIL} people: share with many at once through share_many, or save first"
            )));
        }
        Ok(())
    }

    pub(super) fn with(&self, touched: Touched) -> Result<Self> {
        let mut next = self.clone();
        next.resources
            .retain(|one| (&one.kind, &one.id) != (&touched.kind, &touched.id));
        next.resources.push(touched);
        let changed: usize = next.resources.iter().map(Touched::changed).sum();
        if changed > MAX_CHANGED_ROWS || next.held() > MAX_HELD_ROWS {
            return Err(Error::Limit(
                "one transaction changes too many rights: save first".into(),
            ));
        }
        Ok(next)
    }

    pub(super) fn name(&mut self, people: Vec<i64>) {
        self.met.extend(people);
        self.met.sort_unstable();
        self.met.dedup();
    }

    fn held(&self) -> usize {
        let rows = |one: &Touched| 1 + shares(&one.before).len() + shares(&one.after).len();
        self.resources.iter().map(rows).sum()
    }
}

fn shares(state: &Value) -> &[Value] {
    state["shares"].as_array().map_or(&[], Vec::as_slice)
}

impl Touched {
    fn changed(&self) -> usize {
        let (before, after) = (&self.before, &self.after);
        if before.is_null() || after.is_null() {
            let created = usize::from(!after.is_null());
            let removed = usize::from(!before.is_null() && after.is_null());
            return created * (1 + shares(after).len()) + removed;
        }
        let by_id = |state: &Value| -> HashMap<i64, Value> {
            let one = |share: &Value| Some((share["id"].as_i64()?, share.clone()));
            shares(state).iter().filter_map(one).collect()
        };
        let (old, new) = (by_id(before), by_id(after));
        let written = new.iter().filter(|(id, share)| old.get(id) != Some(share));
        let dropped = old.keys().filter(|id| !new.contains_key(id));
        let row = |state: &Value| (state["owner_id"].clone(), state["guard"].clone());
        written.count() + dropped.count() + usize::from(row(before) != row(after))
    }
}
