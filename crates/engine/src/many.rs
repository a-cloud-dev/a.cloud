use std::collections::BTreeSet;
use std::sync::Arc;

use acloud_apps::settings::SettingChange;
use acloud_apps::{
    ComponentInstall, ComponentSet, Cutover, DEFAULT_COMPONENT_SCOPE, Install, PackageFile,
    PluginArtwork, PluginRegistry, RequestedCapability, Switched, Trust, registries, switch_set,
    trust,
};
use acloud_base::Tx;
use acloud_core::iam::{By, Operator};
use acloud_platform::servers::{allow_on, approve_on, remove_on};
use acloud_platform::{ApprovedServer, NewSecret, configure_on};

use super::failure::Failure;
use super::generations::Serving;
use super::install::{described, hash_of, new_code, package_files, requested, settle, staging};
use super::running::Core;

pub struct WantedSecret {
    pub app: String,
    pub name: String,
    pub new: NewSecret,
}

#[derive(Default)]
pub struct SetChange {
    pub revision: i64,
    pub named: Vec<String>,
    pub sources: Vec<PluginRegistry>,
    pub trusted: Vec<String>,
    pub installs: Vec<Install>,
    pub on: Vec<String>,
    pub off: Vec<String>,
    pub removed: Vec<String>,
    pub settings: Vec<(String, Vec<SettingChange>)>,
    pub gone_servers: Vec<(String, String, i32)>,
    pub servers: Vec<(String, ApprovedServer)>,
    pub opened: Vec<(String, String, i32)>,
    pub secrets: Vec<WantedSecret>,
}

struct Parts<'a> {
    app: &'a Install,
    blob_hash: String,
    capabilities: Vec<RequestedCapability<'a>>,
    artwork: Option<Vec<PluginArtwork>>,
    files: Vec<PackageFile>,
}

impl<'a> Parts<'a> {
    fn of(app: &'a Install) -> Self {
        Self {
            blob_hash: hash_of(&app.code),
            capabilities: requested(app),
            artwork: described(app),
            files: package_files(app),
            app,
        }
    }

    fn install(&self, revision: i64) -> ComponentInstall<'_> {
        ComponentInstall {
            scope: DEFAULT_COMPONENT_SCOPE,
            staging: staging(self.app, &self.blob_hash, &self.files),
            capabilities: &self.capabilities,
            connections: &self.app.connections,
            subscriptions: self.app.subscriptions.as_deref(),
            artwork: self.artwork.as_deref(),
            page: self.app.page.as_ref(),
            expected_revision: revision,
            cutover: Cutover::Drain,
            turn_on: true,
        }
    }
}

impl SetChange {
    async fn add_sources(&self, tx: &mut Tx, by: &By<'_>) -> Result<(), Failure> {
        for source in &self.sources {
            registries::add(tx, source, by).await?;
        }
        for source in &self.trusted {
            trust(tx, Trust::Registry(source), true, by).await?;
        }
        Ok(())
    }

    async fn configure(&self, core: &Core, tx: &mut Tx, by: &By<'_>) -> Result<(), Failure> {
        let c = tx.conn().await?;
        for (app, settings) in &self.settings {
            let at = (DEFAULT_COMPONENT_SCOPE, app.as_str());
            configure_on(c, at, settings, by).await?;
        }
        for (app, host, port) in &self.gone_servers {
            let at = (DEFAULT_COMPONENT_SCOPE, app.as_str());
            remove_on(c, at, (host, *port), by).await?;
        }
        for (app, server) in &self.servers {
            let at = (DEFAULT_COMPONENT_SCOPE, app.as_str());
            approve_on(c, at, server, by).await?;
        }
        for (app, host, port) in &self.opened {
            let at = (DEFAULT_COMPONENT_SCOPE, app.as_str());
            allow_on(c, at, (host, *port), by).await?;
        }
        for WantedSecret { app, name, new } in &self.secrets {
            let at = (DEFAULT_COMPONENT_SCOPE, app.as_str(), name.as_str());
            let secrets = &core.services.capabilities.secrets;
            secrets.administer_on(c, at, Some(new), by).await?;
        }
        Ok(())
    }

    async fn carry_out(
        &self,
        core: &Core,
        (tx, installs): (&mut Tx, &[ComponentInstall<'_>]),
        by: &By<'_>,
    ) -> Result<Switched, Failure> {
        let set = ComponentSet {
            scope: DEFAULT_COMPONENT_SCOPE,
            expected_revision: self.revision,
            named: &self.named,
            installs,
            on: &self.on,
            off: &self.off,
            removed: &self.removed,
        };
        let switched = switch_set(tx, &set, by).await?;
        self.configure(core, tx, by).await?;
        Ok(switched)
    }
}

impl Core {
    pub(super) async fn try_set(
        &self,
        change: &SetChange,
        operator: &Operator,
    ) -> Result<(), Failure> {
        let parts: Vec<Parts<'_>> = change.installs.iter().map(Parts::of).collect();
        let installs: Vec<_> = parts
            .iter()
            .map(|one| one.install(change.revision))
            .collect();
        let by = operator.by(&self.cloud);
        let mut tx = self.cloud.base.begin();
        change.add_sources(&mut tx, &by).await?;
        change.carry_out(self, (&mut tx, &installs), &by).await?;
        Ok(())
    }

    pub(super) async fn apply_set(
        &self,
        change: SetChange,
        operator: &Operator,
    ) -> Result<(), Failure> {
        self.try_set(&change, operator).await?;
        let change = &self.packed(change).await?;
        let by = operator.by(&self.cloud);
        let mut tx = self.cloud.base.begin();
        change.add_sources(&mut tx, &by).await?;
        tx.commit().await?;
        let parts: Vec<Parts<'_>> = change.installs.iter().map(Parts::of).collect();
        let installs: Vec<_> = parts
            .iter()
            .map(|one| one.install(change.revision))
            .collect();
        let Some(graph) = self.graph_after(change, &installs, &by).await? else {
            let mut tx = self.cloud.base.begin();
            change.carry_out(self, (&mut tx, &installs), &by).await?;
            return Ok(tx.commit().await?);
        };
        let number = self.next_number().await?;
        let unstored: Vec<_> = change.installs.iter().filter_map(new_code).collect();
        let prepared = self.prepare(number, &graph, &unstored).await?;
        let _switching = self.switching.lock().await;
        let outcome = self
            .switched((change, &installs), (&graph, &prepared), operator)
            .await;
        match outcome {
            Ok(()) => {
                self.install(prepared);
                Ok(())
            }
            Err(error) => {
                self.retire(Arc::new(prepared));
                Err(error)
            }
        }
    }

    async fn packed(&self, mut change: SetChange) -> Result<SetChange, Failure> {
        let mut installs = Vec::with_capacity(change.installs.len());
        for install in std::mem::take(&mut change.installs) {
            installs.push(self.compressed(install).await?);
        }
        Ok(SetChange { installs, ..change })
    }

    async fn graph_after(
        &self,
        change: &SetChange,
        installs: &[ComponentInstall<'_>],
        by: &By<'_>,
    ) -> Result<Option<acloud_apps::Graph>, Failure> {
        let mut tx = self.cloud.base.begin();
        let switched = change.carry_out(self, (&mut tx, installs), by).await?;
        Ok(switched.generation.map(|generation| generation.graph))
    }

    async fn switched(
        &self,
        (change, installs): (&SetChange, &[ComponentInstall<'_>]),
        (graph, prepared): (&acloud_apps::Graph, &Serving),
        operator: &Operator,
    ) -> Result<(), Failure> {
        let by = operator.by(&self.cloud);
        let is_same = self.graph_after(change, installs, &by).await?.as_ref() == Some(graph);
        self.require_unchanged(prepared.number, is_same, change.revision)
            .await?;
        let known = acloud_apps::installed(&mut *self.cloud.connection().await?).await?;
        let known: BTreeSet<&str> = known.iter().map(|app| app.id.as_str()).collect();
        for (app, install) in change.installs.iter().zip(installs) {
            let first = (!known.contains(app.plugin.as_str())).then_some(&install.staging);
            self.ready((app, operator), first).await?;
        }
        let members = graph.order.iter();
        let turned = members.filter(|member| change.on.contains(&member.plugin));
        let turned: Vec<_> = turned.cloned().collect();
        self.services.upgrade(&turned, &by).await?;
        self.try_new_parts(prepared).await?;
        let mut tx = self.cloud.base.begin();
        let switched = change.carry_out(self, (&mut tx, installs), &by).await?;
        for returned in &switched.returned {
            settle(&mut tx, returned).await?;
        }
        let is_planned = switched
            .generation
            .is_some_and(|now| now.graph == *graph && now.generation == prepared.number);
        self.require_unchanged(prepared.number, is_planned, change.revision)
            .await?;
        Ok(tx.commit().await?)
    }
}
