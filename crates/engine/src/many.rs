use std::collections::BTreeSet;
use std::sync::Arc;

use acloud_apps::pools::{PoolChange, place, remove_pool, set_pool};
use acloud_apps::settings::SettingChange;
use acloud_apps::{
    Brought, ComponentInstall, ComponentSet, Cutover, DEFAULT_COMPONENT_SCOPE, Install,
    PackageFile, PluginArtwork, PluginRegistry, RequestedCapability, Switched, begin_run, bring_in,
    end_run, switch_set, undo_run,
};
use acloud_base::Tx;
use acloud_core::iam::{By, Operator};
use acloud_platform::secrets::{KeptSecret, kept_for};
use acloud_platform::servers::{ServerChange, change_on};
use acloud_platform::{NewSecret, configure_on};

use super::failure::Failure;
use super::generations::Serving;
use super::install::{described, hash_of, new_code, package_files, requested, settle, staging};
use super::running::Core;

const UNDOING: &str = "undo-failed-change";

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
    pub servers: Vec<(String, ServerChange)>,
    pub secrets: Vec<WantedSecret>,
    pub pools: PoolChange,
}

#[derive(Debug, Default)]
pub struct Tried {
    pub forgotten: Vec<KeptSecret>,
    pub returned: Vec<String>,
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
    async fn add_sources(&self, tx: &mut Tx, by: &By<'_>) -> Result<Brought, Failure> {
        Ok(bring_in(tx, (&self.sources, &self.trusted), by).await?)
    }

    async fn secrets(&self, tx: &mut Tx) -> Result<BTreeSet<KeptSecret>, Failure> {
        let apps = self.named.iter().chain(&self.removed);
        let apps: Vec<&str> = apps.map(String::as_str).collect();
        Ok(kept_for(tx.conn().await?, DEFAULT_COMPONENT_SCOPE, &apps).await?)
    }

    async fn configure(&self, core: &Core, tx: &mut Tx, by: &By<'_>) -> Result<(), Failure> {
        let c = tx.conn().await?;
        for (app, settings) in &self.settings {
            let at = (DEFAULT_COMPONENT_SCOPE, app.as_str());
            configure_on(c, at, settings, by).await?;
        }
        for (app, servers) in &self.servers {
            let at = (DEFAULT_COMPONENT_SCOPE, app.as_str());
            change_on(c, at, servers, by).await?;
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
        for (pool, servers) in &self.pools.set {
            set_pool(tx, pool, *servers, by).await?;
        }
        let switched = switch_set(tx, &set, by).await?;
        for (app, pool) in &self.pools.placed {
            place(tx, app, pool.as_deref(), by).await?;
        }
        for pool in &self.pools.removed {
            remove_pool(tx, pool, by).await?;
        }
        self.configure(core, tx, by).await?;
        Ok(switched)
    }
}

impl Core {
    pub(super) async fn try_set(
        &self,
        change: &SetChange,
        operator: &Operator,
    ) -> Result<Tried, Failure> {
        let parts: Vec<Parts<'_>> = change.installs.iter().map(Parts::of).collect();
        let installs: Vec<_> = parts
            .iter()
            .map(|one| one.install(change.revision))
            .collect();
        let by = operator.by(&self.cloud);
        let mut tx = self.cloud.base.begin();
        drop(change.add_sources(&mut tx, &by).await?);
        let before = change.secrets(&mut tx).await?;
        let switched = change.carry_out(self, (&mut tx, &installs), &by).await?;
        let after: BTreeSet<_> = change.secrets(&mut tx).await?;
        let is_kept = |one: &KeptSecret| {
            let mut kept = after.iter();
            kept.any(|other| (&one.app, &one.name) == (&other.app, &other.name))
        };
        let returned = switched.returned.iter().filter_map(|one| one.app());
        Ok(Tried {
            forgotten: before.into_iter().filter(|one| !is_kept(one)).collect(),
            returned: returned.map(str::to_owned).collect(),
        })
    }

    pub(super) async fn apply_set(
        &self,
        change: SetChange,
        operator: &Operator,
    ) -> Result<(), Failure> {
        let change = &self.packed(change).await?;
        let by = operator.by(&self.cloud);
        let key = operator.key().ok_or(acloud_base::Error::Forbidden)?;
        let at = (&*key.manager, &*key.set, &*self.cloud.servers.name());
        let mut tx = self.cloud.base.begin();
        let brought = change.add_sources(&mut tx, &by).await?;
        let run = begin_run(&mut tx, at, &brought, &by).await?;
        tx.commit().await?;
        let Err(error) = self.carried_through((change, run), operator).await else {
            return Ok(());
        };
        let sources = self.undone(run).await.unwrap_or_else(|why| {
            tracing::error!(%why, "the sources of a failed change stay");
            brought.names()
        });
        if sources.is_empty() {
            return Err(error);
        }
        Err(Failure::SourcesStay {
            error: Box::new(error),
            sources,
        })
    }

    async fn undone(&self, run: i64) -> Result<Vec<String>, Failure> {
        let mut tx = self.cloud.base.begin();
        let stays = undo_run(&mut tx, run, &By::System(UNDOING)).await?;
        tx.commit().await?;
        Ok(stays)
    }

    async fn carried_through(
        &self,
        (change, run): (&SetChange, i64),
        operator: &Operator,
    ) -> Result<(), Failure> {
        let by = operator.by(&self.cloud);
        let parts: Vec<Parts<'_>> = change.installs.iter().map(Parts::of).collect();
        let installs: Vec<_> = parts
            .iter()
            .map(|one| one.install(change.revision))
            .collect();
        let Some(graph) = self.graph_after(change, &installs, &by).await? else {
            let mut tx = self.cloud.base.begin();
            change.carry_out(self, (&mut tx, &installs), &by).await?;
            end_run(&mut tx, run, &by).await?;
            return Ok(tx.commit().await?);
        };
        let number = self.next_number().await?;
        let unstored: Vec<_> = change.installs.iter().filter_map(new_code).collect();
        let prepared = self.prepare(number, &graph, &unstored).await?;
        let _switching = self.switching.lock().await;
        let outcome = self
            .switched((change, &installs, run), (&graph, &prepared), operator)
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
        (change, installs, run): (&SetChange, &[ComponentInstall<'_>], i64),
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
        end_run(&mut tx, run, &by).await?;
        Ok(tx.commit().await?)
    }
}
