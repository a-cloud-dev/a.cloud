use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::super::{Capabilities, CapabilityError, CapabilityResult, Invocation, Principal};
use super::{node_of, refused};
use crate::files::{Entry, Permissions};

const COVERING: &str = include_str!("../../../sql/plugins/covering_file_grants.sql");

#[derive(sqlx::FromRow)]
struct Covering {
    of_node: i64,
    node_id: i64,
    person_id: i64,
    can_write: bool,
    given_at: i64,
}

pub(in crate::capabilities) struct Access {
    pub(super) grantor: i64,
    pub(super) since: i64,
    pub(super) entry: Entry,
    pub(super) viewer: i64,
    acting: Option<i64>,
    is_write_given: bool,
}

impl Access {
    pub(super) fn writes(&self, entry: &Entry) -> bool {
        let needed = if entry.node.is_dir {
            Permissions::CREATE
        } else {
            Permissions::UPDATE
        };
        self.acting.is_some() && self.is_write_given && entry.permissions.allows(needed)
    }

    pub(in crate::capabilities) fn is_writable(&self) -> bool {
        self.writes(&self.entry)
    }
}

type Seen = HashMap<(i64, i64), Entry>;

fn under(grant: &Covering, acting: Option<i64>, seen: &Seen) -> Option<Access> {
    let given = seen.get(&(grant.person_id, grant.node_id))?;
    seen.get(&(grant.person_id, grant.of_node))?;
    let viewer = acting.unwrap_or(grant.person_id);
    let entry = seen.get(&(viewer, grant.of_node))?;
    let is_write_given = grant.can_write
        && (given.permissions.allows(Permissions::UPDATE)
            || given.permissions.allows(Permissions::CREATE));
    Some(Access {
        grantor: grant.person_id,
        since: grant.given_at,
        entry: entry.clone(),
        viewer,
        acting,
        is_write_given,
    })
}

fn acting_of(invocation: &Invocation) -> Option<i64> {
    match &invocation.principal {
        Principal::User(person) => Some(*person),
        Principal::Service(_) => None,
    }
}

impl Capabilities {
    pub(super) async fn seen(&self, person: i64, nodes: &[i64]) -> CapabilityResult<Vec<Entry>> {
        match self.files()?.find_each(person, nodes).await {
            Ok(found) => Ok(found
                .into_iter()
                .filter(|entry| entry.permissions.allows(Permissions::READ))
                .collect()),
            Err(crate::Error::Forbidden) => Ok(Vec::new()),
            Err(error) => Err(refused(error)),
        }
    }

    pub(in crate::capabilities) async fn opening(
        &self,
        invocation: &Invocation,
        file: &str,
        people: &[i64],
    ) -> CapabilityResult<Vec<i64>> {
        let node = node_of(file)?;
        self.file_access(invocation, node).await?;
        self.files()?.readers(node, people).await.map_err(refused)
    }

    pub(super) async fn file_access(
        &self,
        invocation: &Invocation,
        node: i64,
    ) -> CapabilityResult<Access> {
        let holder = (invocation.tenant.as_str(), invocation.plugin.as_str());
        self.access_of(holder, acting_of(invocation), node).await
    }

    pub(in crate::capabilities) async fn access_of(
        &self,
        holder: (&str, &str),
        acting: Option<i64>,
        node: i64,
    ) -> CapabilityResult<Access> {
        let mut found = self.access_each(holder, acting, &[node]).await?;
        found.remove(&node).ok_or(CapabilityError::NotFound)
    }

    pub(super) async fn file_access_each(
        &self,
        invocation: &Invocation,
        nodes: &[i64],
    ) -> CapabilityResult<HashMap<i64, Access>> {
        let holder = (invocation.tenant.as_str(), invocation.plugin.as_str());
        self.access_each(holder, acting_of(invocation), nodes).await
    }

    async fn access_each(
        &self,
        (tenant, plugin): (&str, &str),
        acting: Option<i64>,
        nodes: &[i64],
    ) -> CapabilityResult<HashMap<i64, Access>> {
        let covering: Vec<Covering> = sqlx::query_as(COVERING)
            .bind(nodes)
            .bind(tenant)
            .bind(plugin)
            .bind(acting.is_none())
            .fetch_all(&self.db)
            .await?;
        let seen = self.seen_under(&covering, acting).await?;
        let mut found: HashMap<i64, Access> = HashMap::new();
        for grant in &covering {
            if found
                .get(&grant.of_node)
                .is_some_and(|one| one.is_write_given)
            {
                continue;
            }
            let Some(access) = under(grant, acting, &seen) else {
                continue;
            };
            if access.is_write_given {
                found.insert(grant.of_node, access);
            } else {
                found.entry(grant.of_node).or_insert(access);
            }
        }
        Ok(found)
    }

    async fn seen_under(
        &self,
        covering: &[Covering],
        acting: Option<i64>,
    ) -> CapabilityResult<Seen> {
        let mut wanted: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
        for grant in covering {
            let theirs = wanted.entry(grant.person_id).or_default();
            theirs.extend([grant.node_id, grant.of_node]);
            if let Some(person) = acting {
                wanted.entry(person).or_default().insert(grant.of_node);
            }
        }
        let mut seen = Seen::new();
        for (person, nodes) in wanted {
            let nodes: Vec<i64> = nodes.into_iter().collect();
            for entry in self.seen(person, &nodes).await? {
                seen.insert((person, entry.node.id), entry);
            }
        }
        Ok(seen)
    }
}
