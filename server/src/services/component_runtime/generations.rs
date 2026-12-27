use std::collections::{HashMap, HashSet};
use std::sync::{Arc, PoisonError, atomic::Ordering};
use std::time::{Duration, Instant};

use acloud_apps::{
    ArtifactRef, ComponentError, Cutover, DEFAULT_COMPONENT_SCOPE, Expected, Generation, Graph, To,
    Which,
};
use acloud_runtime::{Edge, GenerationId, GenerationSpec, PART, PluginId, PreparedPlugin, Wanted};
use bytes::Bytes;
use tokio_util::task::{TaskTracker, task_tracker::TaskTrackerToken};

use super::agenda::SHELL_INTERFACE;
use super::engine::{Engine, HANDLER_INTERFACE, PAGE_INTERFACE, SERVE_INTERFACE};
use super::failure::RuntimeFailure;
use crate::support::by::Operator;

const RETRY_REFUSED_AFTER: Duration = Duration::from_secs(30);

pub(crate) struct Switch {
    pub(crate) target: Target,
    pub(crate) expected_revision: i64,
    pub(crate) cutover: Cutover,
    pub(crate) operator: Operator,
}

pub(crate) enum Target {
    Artifacts(Vec<ArtifactRef>),
    Earlier(i64),
}

pub(crate) struct Status {
    pub(crate) revision: i64,
    pub(crate) active: Option<Generation>,
    pub(crate) serving: Option<i64>,
    pub(crate) failure: Option<String>,
    pub(crate) retained: Vec<i64>,
    pub(crate) stats: acloud_runtime::Stats,
    pub(crate) dropped_audit_records: u64,
}

pub(super) struct Serving {
    pub(super) number: i64,
    pub(super) id: GenerationId,
    pub(super) http_plugins: HashSet<String>,
    pub(super) page_plugins: HashSet<String>,
    pub(super) permanent: HashSet<String>,
    pub(super) digests: HashMap<String, String>,
    pub(super) works_without: HashMap<String, Vec<String>>,
    pub(super) serve_plugins: HashSet<String>,
    pub(super) shell_plugins: HashSet<String>,
    pub(super) left_out: HashSet<String>,
    pub(super) preparing: HashMap<String, Wanted>,
    pub(super) preparations_ended: u64,
    users: TaskTracker,
}

pub(crate) struct Lease {
    pub(super) serving: Arc<Serving>,
    _user: TaskTrackerToken,
}

#[derive(Clone)]
pub(super) struct Refusal {
    number: i64,
    reason: String,
    at: Instant,
}

impl Engine {
    pub(super) fn leased(&self, number: i64) -> Option<Lease> {
        self.serving
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .filter(|serving| serving.number == number)
            .map(|serving| Lease {
                serving: serving.clone(),
                _user: serving.users.token(),
            })
    }

    pub(super) async fn synchronize(&self) -> Result<Lease, RuntimeFailure> {
        let _loading = self.loading.lock().await;
        loop {
            let active = self.active_number().await?;
            if let Some(lease) = self.leased(active)
                && !self.has_newly_ready(&lease.serving)
            {
                return Ok(lease);
            }
            let is_refused =
                |r: Refusal| r.number == active && r.at.elapsed() < RETRY_REFUSED_AFTER;
            if self.refusal().is_some_and(is_refused) {
                return Err(RuntimeFailure::NotServing);
            }
            let loaded = self.load(active).await;
            let _switching = self.switching.lock().await;
            let is_current = matches!(self.active_number().await, Ok(now) if now == active);
            match loaded {
                Ok(serving) if is_current => {
                    self.install(serving);
                    return self.leased(active).ok_or(RuntimeFailure::NotServing);
                }
                Ok(serving) => self.retire(Arc::new(serving)),
                Err(error) if is_current => {
                    tracing::error!(generation = active, %error, "component generation refused");
                    self.refuse(active, &error);
                    return Err(RuntimeFailure::NotServing);
                }
                Err(_) => {}
            }
        }
    }

    pub(super) async fn switch(&self, switch: Switch) -> Result<Generation, RuntimeFailure> {
        let number = self.next_number().await?;
        let graph = self.intended(&switch).await?;
        let prepared = self.prepare(number, &graph, None).await?;
        let _switching = self.switching.lock().await;
        let ready = self.made_ready(&switch, &graph, &prepared).await;
        if let Err(error) = ready {
            self.retire(Arc::new(prepared));
            return Err(error);
        }
        let outcome = self.commit(&switch).await;
        match outcome {
            Ok(generation) if generation.generation == number && generation.graph == graph => {
                self.install(prepared);
                Ok(generation)
            }
            Ok(generation) => {
                self.retire(Arc::new(prepared));
                Ok(generation)
            }
            Err(error) => {
                self.retire(Arc::new(prepared));
                Err(error.into())
            }
        }
    }

    async fn made_ready(
        &self,
        switch: &Switch,
        graph: &Graph,
        prepared: &Serving,
    ) -> Result<(), RuntimeFailure> {
        let is_same = self.intended(switch).await? == *graph;
        self.require_unchanged(prepared.number, is_same, switch.expected_revision)
            .await?;
        let by = switch.operator.by(&self.cloud);
        self.services.upgrade(&graph.order, &by).await?;
        self.try_new_parts(prepared).await
    }

    async fn commit(&self, switch: &Switch) -> Result<Generation, ComponentError> {
        let by = switch.operator.by(&self.cloud);
        let to = match &switch.target {
            Target::Artifacts(artifacts) => To::Releases(artifacts),
            Target::Earlier(generation) => To::Generation(*generation),
        };
        let expected = Expected::Revision(switch.expected_revision);
        let mut tx = self.cloud.base.begin();
        let generation = acloud_apps::switch(
            &mut tx,
            DEFAULT_COMPONENT_SCOPE,
            to,
            expected,
            switch.cutover,
            &by,
        )
        .await?;
        tx.commit().await?;
        Ok(generation)
    }

    async fn intended(&self, switch: &Switch) -> Result<Graph, RuntimeFailure> {
        let conflict = |actual| {
            RuntimeFailure::Component(ComponentError::Conflict {
                expected: switch.expected_revision,
                actual,
            })
        };
        let (revision, graph) = match &switch.target {
            Target::Artifacts(artifacts) => {
                let by = switch.operator.by(&self.cloud);
                let base = &self.cloud.base;
                let plan =
                    acloud_apps::plan_switch(base, DEFAULT_COMPONENT_SCOPE, artifacts, &by).await?;
                (plan.revision, plan.graph)
            }
            Target::Earlier(generation) => {
                let earlier = acloud_apps::generation(
                    &mut *self.cloud.connection().await?,
                    DEFAULT_COMPONENT_SCOPE,
                    Which::Number(*generation),
                )
                .await?
                .ok_or(ComponentError::UnknownGeneration {
                    generation: *generation,
                })?;
                (earlier.revision, earlier.graph)
            }
        };
        if revision == switch.expected_revision {
            Ok(graph)
        } else {
            Err(conflict(revision))
        }
    }

    async fn load(&self, number: i64) -> Result<Serving, RuntimeFailure> {
        let generation = acloud_apps::generation(
            &mut *self.cloud.connection().await?,
            DEFAULT_COMPONENT_SCOPE,
            Which::Number(number),
        )
        .await?
        .ok_or(RuntimeFailure::NotServing)?;
        self.prepare(number, &generation.graph, None).await
    }

    pub(super) async fn prepare(
        &self,
        number: i64,
        graph: &Graph,
        unstored: Option<(&ArtifactRef, &Bytes)>,
    ) -> Result<Serving, RuntimeFailure> {
        let kept = self.serving_already(graph).await?;
        let preparations_ended = self.runtime.preparations_ended();
        let sequence = self.sequence.fetch_add(1, Ordering::Relaxed);
        let id = GenerationId::numbered(number, sequence);
        let prepared = self
            .runtime
            .prepare(GenerationSpec {
                id: id.clone(),
                artifacts: self.artifacts(&graph.order, unstored).await?,
                edges: graph.edges.iter().map(edge).collect(),
                unbound: imports(&graph.unbound),
                optional: imports(&graph.optional),
                kept,
            })
            .await
            .map_err(RuntimeFailure::Prepare)?;
        let named = |is_meant: fn(&PreparedPlugin) -> bool| {
            prepared
                .iter()
                .filter(|plugin| is_meant(plugin))
                .map(|plugin| plugin.plugin.as_str().to_owned())
                .collect()
        };
        let left_out = named(|plugin| plugin.is_left_out);
        let preparing = prepared
            .iter()
            .filter_map(|app| Some((app.plugin.as_str().to_owned(), app.preparing.clone()?)))
            .collect();
        let exporting = |interface: &str| {
            prepared
                .iter()
                .filter(|plugin| plugin.shape.export(interface).is_some())
                .map(|plugin| plugin.plugin.as_str().to_owned())
                .collect()
        };
        Ok(Serving {
            number,
            id,
            works_without: missing_peers(&prepared),
            http_plugins: exporting(HANDLER_INTERFACE),
            page_plugins: exporting(PAGE_INTERFACE),
            permanent: exporting(PART),
            digests: graph
                .order
                .iter()
                .map(|member| (member.plugin.clone(), member.digest.clone()))
                .collect(),
            serve_plugins: exporting(SERVE_INTERFACE),
            shell_plugins: exporting(SHELL_INTERFACE),
            left_out,
            preparing,
            preparations_ended,
            users: TaskTracker::new(),
        })
    }

    pub(super) fn install(&self, serving: Serving) {
        let replaced = self
            .serving
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .replace(Arc::new(serving));
        if let Some(old) = replaced {
            self.retire(old);
        }
        *self.refusal.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    pub(super) fn retire(&self, serving: Arc<Serving>) {
        let runtime = self.runtime.clone();
        self.retiring.spawn(async move {
            serving.users.close();
            serving.users.wait().await;
            if let Err(error) = runtime.retire(&serving.id).await {
                tracing::error!(generation = %serving.id, %error, "cannot retire a generation");
            }
        });
    }

    fn refuse(&self, number: i64, error: &RuntimeFailure) {
        *self.refusal.lock().unwrap_or_else(PoisonError::into_inner) = Some(Refusal {
            number,
            reason: error.to_string(),
            at: Instant::now(),
        });
    }

    fn refusal(&self) -> Option<Refusal> {
        self.refusal
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) async fn status(&self) -> Result<Status, RuntimeFailure> {
        let mut c = self.cloud.connection().await?;
        let active =
            acloud_apps::generation(&mut c, DEFAULT_COMPONENT_SCOPE, Which::Active).await?;
        let revision = match &active {
            Some(active) => active.revision,
            None => {
                let standing = acloud_apps::standing(&mut c, DEFAULT_COMPONENT_SCOPE).await?;
                standing.revision
            }
        };
        let kept = acloud_apps::kept(&mut c, DEFAULT_COMPONENT_SCOPE).await?;
        drop(c);
        let number = active.as_ref().map(|generation| generation.generation);
        let serving = self
            .serving
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|serving| serving.number);
        Ok(Status {
            revision,
            failure: self
                .refusal()
                .filter(|refusal| Some(refusal.number) == number)
                .map(|refusal| refusal.reason),
            retained: kept.into_iter().map(|one| one.generation).collect(),
            active,
            serving,
            stats: self.runtime.stats(),
            dropped_audit_records: self.audit.dropped(),
        })
    }
}

fn imports<'a>(named: impl IntoIterator<Item = &'a (String, String)>) -> Vec<(PluginId, String)> {
    named
        .into_iter()
        .map(|(plugin, name)| (PluginId::new(plugin.as_str()), name.clone()))
        .collect()
}

fn missing_peers(prepared: &[PreparedPlugin]) -> HashMap<String, Vec<String>> {
    prepared
        .iter()
        .filter(|plugin| !plugin.works_without.is_empty())
        .map(|plugin| {
            let peers = plugin.works_without.iter();
            (
                plugin.plugin.as_str().to_owned(),
                peers.map(|peer| peer.as_str().to_owned()).collect(),
            )
        })
        .collect()
}

fn edge(bound: &acloud_apps::BoundEdge) -> Edge {
    Edge {
        consumer: PluginId::new(bound.consumer.as_str()),
        interface: bound.interface.clone(),
        provider: PluginId::new(bound.provider.as_str()),
        export: bound.export.clone(),
    }
}
