use std::collections::{BTreeMap, HashMap};

use super::super::{Capabilities, CapabilityError, CapabilityResult, Invocation, Principal};
use super::covering::{Asked, Cover, covers, needed_to_write};
use super::{node_of, refused};
use crate::access::{files_decision, load_zones, trust_in_zone};
use acloud_files::{Entry, Permissions, Which, find, readers};

pub(super) struct Access {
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

const fn acting_of(invocation: &Invocation) -> Option<i64> {
    match &invocation.principal {
        Principal::User(person) => Some(*person),
        Principal::Service(_) => None,
    }
}

impl Capabilities {
    pub async fn require_files_from(
        &self,
        invocation: &Invocation,
        zone: &str,
    ) -> CapabilityResult<()> {
        if acting_of(invocation).is_none() || self.files_open_from(zone).await? {
            return Ok(());
        }
        Err(CapabilityError::Denied)
    }

    pub(in crate::capabilities) async fn files_open_from(
        &self,
        zone: &str,
    ) -> CapabilityResult<bool> {
        let mut connection = self.db.acquire().await?;
        let zones = load_zones(&mut connection).await.map_err(refused)?;
        let decision = files_decision(&zones, &trust_in_zone(&zones, zone));
        Ok(decision.restriction().is_none())
    }

    pub(super) async fn seen(&self, person: i64, nodes: &[i64]) -> CapabilityResult<Vec<Entry>> {
        let (db, ctx) = self.drive_of(person)?;
        let mut c = db.connection().await.map_err(refused)?;
        match find(&mut c, &ctx, Which::Ids(nodes)).await {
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
        let access = self.file_access(invocation, node).await?;
        let (db, ctx) = self.drive_of(access.viewer)?;
        let mut c = db.connection().await.map_err(refused)?;
        readers(&mut c, &ctx, node, people).await.map_err(refused)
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
        let asked = |node: &i64| Asked {
            tenant,
            plugin,
            acting,
            node: *node,
        };
        let asked: Vec<Asked<'_>> = nodes.iter().map(asked).collect();
        let covering = {
            let mut connection = self.db.acquire().await?;
            covers(&mut connection, &asked).await.map_err(refused)?
        };
        let mut of_viewer: BTreeMap<i64, HashMap<i64, Cover>> = BTreeMap::new();
        for (node, cover) in nodes.iter().zip(covering) {
            if let Some(cover) = cover {
                of_viewer
                    .entry(cover.viewer)
                    .or_default()
                    .insert(*node, cover);
            }
        }
        let mut found = HashMap::new();
        for (viewer, covered) in of_viewer {
            let nodes: Vec<i64> = covered.keys().copied().collect();
            for entry in self.seen(viewer, &nodes).await? {
                if let Some(cover) = covered.get(&entry.node.id) {
                    found.insert(entry.node.id, shown(cover, acting, entry));
                }
            }
        }
        Ok(found)
    }
}

const fn shown(cover: &Cover, acting: Option<i64>, entry: Entry) -> Access {
    Access {
        grantor: cover.grantor,
        since: cover.since,
        entry,
        viewer: cover.viewer,
        acting,
        is_write_given: cover.is_write_given,
    }
}
