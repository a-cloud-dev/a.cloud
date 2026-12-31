use std::collections::BTreeSet;

use acloud_apps::withdrawals::{self, Withdrawn};
use acloud_apps::{
    ArtifactRef, BoundEdge, ComponentSubscription, DEFAULT_COMPONENT_SCOPE, InstalledComponent,
    InstalledPlugin, shown_name_in,
};
use acloud_base::{Result, Tx};
use acloud_plugins::PluginManifest;
use acloud_rights::Refusals;

use super::catalog::manifest_of;
use super::events;

pub struct Standing {
    pub revision: i64,
    pub(crate) refused: Refusals,
    pub(crate) releases: Vec<InstalledComponent>,
    pub(crate) members: Vec<ArtifactRef>,
    pub(crate) edges: Vec<BoundEdge>,
    pub(crate) subscriptions: Vec<ComponentSubscription>,
    apps: Vec<InstalledPlugin>,
    withdrawn: Vec<Withdrawn>,
}

impl Standing {
    pub async fn read(snapshot: &mut Tx) -> Result<Self> {
        let c = snapshot.conn().await?;
        let (revision, graph) = acloud_apps::current(c, DEFAULT_COMPONENT_SCOPE).await?;
        let (members, edges) = graph
            .map(|graph| (graph.order, graph.edges))
            .unwrap_or_default();
        Ok(Self {
            revision,
            refused: acloud_rights::refusals(c, DEFAULT_COMPONENT_SCOPE).await?,
            releases: acloud_apps::releases(c).await?,
            subscriptions: acloud_apps::subscriptions(c, DEFAULT_COMPONENT_SCOPE, &members).await?,
            apps: acloud_apps::installed(c).await?,
            withdrawn: withdrawals::withdrawn(c).await?,
            members,
            edges,
        })
    }

    pub fn app(&self, id: &str) -> Option<&InstalledPlugin> {
        self.apps.iter().find(|app| app.id == id)
    }

    pub(crate) fn is_withdrawn(&self, release: &InstalledComponent) -> bool {
        let app = self.app(&release.plugin);
        let source = app.and_then(|app| app.source_registry_id.as_deref());
        source.is_some_and(|source| {
            let covers = |one: &Withdrawn| one.covers(source, &release.plugin, &release.version);
            self.withdrawn.iter().any(covers)
        })
    }

    pub(crate) fn active(&self) -> impl Iterator<Item = &InstalledComponent> {
        self.members
            .iter()
            .filter_map(|member| self.release(&member.plugin, &member.digest))
    }

    pub(crate) fn release(&self, plugin: &str, digest: &str) -> Option<&InstalledComponent> {
        self.releases
            .iter()
            .find(|row| row.plugin == plugin && row.digest == digest)
    }

    pub(crate) fn is_active(&self, release: &InstalledComponent) -> bool {
        self.members
            .iter()
            .any(|member| member.plugin == release.plugin && member.digest == release.digest)
    }

    pub(crate) fn sent_by(&self, plugin: &str) -> BTreeSet<String> {
        let manifest = self.app(plugin).and_then(manifest_of);
        manifest
            .into_iter()
            .flat_map(|found| found.events)
            .map(|event| event.name)
            .collect()
    }

    pub(crate) fn name_of(
        &self,
        plugin: &str,
        offering: Option<&PluginManifest>,
        language: &str,
    ) -> String {
        let offered = offering.filter(|manifest| manifest.id == plugin);
        let offered = offered.map(|found| {
            let names = &found.listing.names;
            names.get(language).unwrap_or(&found.name).as_str()
        });
        let installed = || shown_name_in(&self.app(plugin)?.manifest_json, language);
        events::named(plugin, offered.or_else(installed), language)
    }
}
