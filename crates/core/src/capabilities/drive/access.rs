use std::collections::{BTreeMap, HashMap};

use super::super::{Capabilities, CapabilityError, CapabilityResult, Invocation, Principal};
use super::covering::{Asked, Cover, covers, needed_to_write};
use super::{node_of, refused};
use crate::files::{Entry, Permissions};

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
        self.acting.is_some()
            && self.is_write_given
            && entry.permissions.allows(needed_to_write(entry.node.is_dir))
    }

    pub(super) fn is_writable(&self) -> bool {
        self.writes(&self.entry)
    }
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

    pub(super) async fn access_of(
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
        let asked: Vec<Asked<'_>> = nodes
            .iter()
            .map(|&node| Asked {
                tenant,
                plugin,
                acting,
                node,
            })
            .collect();
        let covering = {
            let mut connection = self.db.acquire().await?;
            covers(&mut connection, &asked).await.map_err(refused)?
        };
        let covered: Vec<(i64, Cover)> = nodes
            .iter()
            .zip(covering)
            .filter_map(|(&node, cover)| Some((node, cover?)))
            .collect();
        let mut wanted: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
        for (node, cover) in &covered {
            wanted.entry(cover.viewer).or_default().push(*node);
        }
        let mut seen: HashMap<(i64, i64), Entry> = HashMap::new();
        for (viewer, theirs) in wanted {
            for entry in self.seen(viewer, &theirs).await? {
                seen.insert((viewer, entry.node.id), entry);
            }
        }
        let access = |(node, cover): (i64, Cover)| {
            let entry = seen.get(&(cover.viewer, node))?.clone();
            let found = Access {
                grantor: cover.grantor,
                since: cover.since,
                entry,
                viewer: cover.viewer,
                acting,
                is_write_given: cover.is_write_given,
            };
            Some((node, found))
        };
        Ok(covered.into_iter().filter_map(access).collect())
    }
}
