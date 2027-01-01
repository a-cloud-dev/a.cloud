use acloud_api::{
    ManagePlanView, OfferedSetting, PlannedAction, PlannedMark, PlannedPool, PlannedSource,
    WantedSecret, WantedServer, WantedState,
};
use acloud_apps::management::{Owned, adopt};
use acloud_apps::registries::without_secrets;
use acloud_apps::{DEFAULT_COMPONENT_SCOPE, unfinished};
use acloud_catalog::{Planned, manifest_of_version, offered_settings, plan_set, present};
use acloud_core::Cloud;
use acloud_core::iam::Operator;
use acloud_platform::Host;
use acloud_platform::secrets::hosts_of;
use acloud_platform::servers::approved;
use acloud_plugins::RegistryClient;

use super::catalog::at;
use super::component_runtime::{Engine, SetChange};

pub(crate) mod form;
mod parts;
mod pools;
mod problem;

pub(crate) use form::read;
use parts::Part;
pub(crate) use problem::Problem;

const LANGUAGE: &str = "en";
const PLAN_VERSION: u8 = 1;

pub(crate) struct Desk<'a> {
    pub(crate) cloud: &'a Cloud,
    pub(crate) client: &'a RegistryClient,
    pub(crate) runtime: &'a Engine,
    pub(crate) operator: Operator,
}

pub(crate) struct Taken<'a> {
    pub(crate) sources: &'a [String],
    pub(crate) pools: &'a [String],
    pub(crate) apps: &'a [String],
}

struct Prepared {
    view: ManagePlanView,
    change: SetChange,
}

fn sealed(mut view: ManagePlanView) -> ManagePlanView {
    let is_kept = |pool: &PlannedPool| pool.mark.is_none();
    view.is_changing = !(view.sources.is_empty()
        && view.pools.iter().all(is_kept)
        && view
            .apps
            .iter()
            .all(|app| app.action == PlannedAction::Nothing));
    let text = serde_json::json!(view).to_string();
    view.seen = blake3::hash(text.as_bytes()).to_hex().to_string();
    view
}

fn sources(planned: &Planned, wanted: &WantedState) -> Vec<PlannedSource> {
    let all = wanted.sources.iter();
    let all = all.filter_map(|(id, source)| {
        let moved = planned.sources.iter().any(|one| one.id == *id);
        let is_newly_trusted = planned.trusted.contains(id);
        let mark = match moved {
            true if planned.added.contains(id) => PlannedMark::Add,
            false if !is_newly_trusted => return None,
            _ => PlannedMark::Change,
        };
        Some(PlannedSource {
            id: id.clone(),
            mark,
            url: without_secrets(&source.url),
            public_key: source.public_key.trim().to_ascii_lowercase(),
            is_newly_trusted,
        })
    });
    all.collect()
}

fn first_view(planned: &Planned, wanted: &WantedState) -> ManagePlanView {
    ManagePlanView {
        version: PLAN_VERSION,
        seen: String::new(),
        revision: planned.revision,
        is_changing: false,
        sources: sources(planned, wanted),
        pools: planned.pools.shown.clone(),
        apps: planned.apps.clone(),
        notes: [planned.notes.as_slice(), &planned.skipped].concat(),
    }
}

impl Desk<'_> {
    async fn prepared(&self, wanted: &WantedState) -> Result<Prepared, Problem> {
        let by = self.operator.by(self.cloud);
        let planned = plan_set(&at(self.cloud, self.client), &by, wanted).await?;
        let mut view = first_view(&planned, wanted);
        view.notes.extend(self.half_way().await?);
        let mut change = SetChange {
            revision: planned.revision,
            named: wanted.apps.keys().cloned().collect(),
            sources: planned.sources,
            trusted: planned.trusted,
            installs: planned.installs,
            on: planned.on,
            off: planned.off,
            removed: planned.removed,
            settings: planned.settings,
            pools: planned.pools.change,
            ..SetChange::default()
        };
        let host = laravel::resolve::<Host>().await;
        let host = host.map_err(|error| Problem::Other(error.into()))?;
        let asked = (view.pools.as_slice(), &planned.pools.wanted);
        let mut problems = pools::lacks_room(self.cloud, asked).await?;
        for plan in &mut view.apps {
            let Some((id, wanted)) = wanted.apps.get_key_value(&plan.app) else {
                continue;
            };
            let manifest = &planned.manifests[id];
            let part = Part {
                id,
                wanted,
                manifest,
            };
            problems.extend(part.servers(self.cloud, (plan, &mut change)).await?);
            let kept = (self.cloud, &host.secrets, &by);
            problems.extend(part.secrets(kept, (plan, &mut change)).await?);
        }
        if !problems.is_empty() {
            return Err(Problem::wrong(problems));
        }
        let changes = self.runtime.changes(self.operator.clone()).await?;
        let tried = changes.try_set(change).await.map_err(Problem::from);
        let (change, tried) = tried.map_err(|problem| {
            problem
                .with_everything_new(&view)
                .with_skipped(&planned.skipped)
        })?;
        let problems = parts::consequences(&mut view, (wanted, &planned.manifests), tried);
        if !problems.is_empty() {
            return Err(Problem::wrong(problems));
        }
        let mut view = sealed(view);
        view.pools = pools::with_running(self.cloud, view.pools);
        Ok(Prepared { view, change })
    }

    async fn half_way(&self) -> Result<Vec<String>, Problem> {
        let Some(key) = self.operator.key() else {
            return Ok(Vec::new());
        };
        let mut c = self.cloud.connection().await?;
        let last = unfinished(&mut c, (&key.manager, &key.set)).await?;
        Ok(last.map(parts::half_way).unwrap_or_default())
    }

    pub(crate) async fn plan(&self, wanted: &WantedState) -> Result<ManagePlanView, Problem> {
        Ok(self.prepared(wanted).await?.view)
    }

    pub(crate) async fn apply(
        &self,
        wanted: &WantedState,
        seen: &str,
    ) -> Result<ManagePlanView, Problem> {
        let Prepared { view, change } = self.prepared(wanted).await?;
        if view.seen != seen {
            return Err(Problem::changed());
        }
        let changes = self.runtime.changes(self.operator.clone()).await?;
        changes.apply_set(change).await?;
        Ok(view)
    }

    pub(crate) async fn adopt(&self, what: &Taken<'_>) -> Result<(), Problem> {
        let by = self.operator.by(self.cloud);
        let mut tx = self.cloud.base.begin();
        for source in what.sources {
            adopt(&mut tx, Owned::Source(source), &by).await?;
        }
        for pool in what.pools {
            adopt(&mut tx, Owned::Pool(pool), &by).await?;
        }
        for app in what.apps {
            adopt(&mut tx, Owned::App(app), &by).await?;
        }
        Ok(tx.commit().await?)
    }

    pub(crate) async fn state(&self, set: &str) -> Result<WantedState, Problem> {
        let by = self.operator.by(self.cloud);
        let (mut state, manifests) = present(&self.cloud.base, &by, set).await?;
        for (id, app) in &mut state.apps {
            let place = (DEFAULT_COMPONENT_SCOPE, id.as_str());
            let mut connection = self.cloud.connection().await?;
            let servers = approved(&mut connection, place).await?;
            app.servers = servers
                .into_iter()
                .map(|server| WantedServer {
                    need: server.need,
                    host: server.host,
                    port: u16::try_from(server.port).unwrap_or_default(),
                    in_network: server.in_network,
                })
                .collect();
            let Some(manifest) = manifests.get(id) else {
                continue;
            };
            let names = manifest.secrets.keys().chain(manifest.signing.keys());
            let names: Vec<&str> = names.map(String::as_str).collect();
            let hosts = hosts_of(&mut connection, place, &names).await?;
            let secrets = hosts
                .into_iter()
                .map(|(name, host)| (name, WantedSecret { value: None, host }));
            app.secrets = secrets.collect();
        }
        Ok(state)
    }

    pub(crate) async fn settings(
        &self,
        app: &str,
        version: Option<&str>,
    ) -> Result<(String, Vec<OfferedSetting>), Problem> {
        let by = self.operator.by(self.cloud);
        let at = at(self.cloud, self.client);
        let manifest = manifest_of_version(&at, &by, (app, version)).await?;
        let settings = offered_settings(&manifest, LANGUAGE);
        Ok((manifest.version, settings))
    }
}
