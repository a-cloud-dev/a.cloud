use std::collections::{HashMap, HashSet};
use std::sync::{Arc, PoisonError, atomic::Ordering};
use std::time::{Duration, Instant};

use acloud_core::plugins::{
    Activation, ArtifactRef, ComponentError, Cutover, DEFAULT_COMPONENT_SCOPE, Generation, Graph,
    Rollback,
};
use acloud_runtime::{Edge, GenerationId, GenerationSpec, PART, PluginId, PreparedPlugin};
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
    pub(super) preparing: HashSet<String>,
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
        let _switch = self.switching.lock().await;
        let active = self.active_number().await?;
        if let Some(lease) = self.leased(active)
            && !self.has_newly_ready(&lease.serving)
        {
            return Ok(lease);
        }
        if self
            .refusal()
            .is_some_and(|r| r.number == active && r.at.elapsed() < RETRY_REFUSED_AFTER)
        {
            return Err(RuntimeFailure::NotServing);
        }
        match self.load(active).await {
            Ok(serving) => self.install(serving),
            Err(error) => {
                tracing::error!(generation = active, %error, "component generation refused");
                self.refuse(active, &error);
                return Err(RuntimeFailure::NotServing);
            }
        }
        self.leased(active).ok_or(RuntimeFailure::NotServing)
    }

    pub(super) async fn switch(&self, switch: Switch) -> Result<Generation, RuntimeFailure> {
        let _switching = self.switching.lock().await;
        let plugins = &self.cloud.plugins;
        let number = plugins
            .generations
            .active_number(DEFAULT_COMPONENT_SCOPE)
            .await?
            .unwrap_or(0)
            + 1;
        let graph = self.intended(&switch).await?;
        let prepared = self.prepare(number, &graph, None).await?;
        let ready = match self.services.upgrade(&graph.order).await {
            Ok(()) => self.try_new_parts(&prepared).await,
            Err(error) => Err(error.into()),
        };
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

    async fn commit(&self, switch: &Switch) -> Result<Generation, ComponentError> {
        let plugins = &self.cloud.plugins;
        let by = switch.operator.by(&self.cloud);
        match &switch.target {
            Target::Artifacts(artifacts) => {
                plugins
                    .generations
                    .activate(
                        &Activation {
                            scope: DEFAULT_COMPONENT_SCOPE,
                            artifacts,
                            expected_revision: switch.expected_revision,
                            cutover: switch.cutover,
                        },
                        &by,
                    )
                    .await
            }
            Target::Earlier(generation) => {
                plugins
                    .generations
                    .roll_back(
                        &Rollback {
                            scope: DEFAULT_COMPONENT_SCOPE,
                            generation: *generation,
                            expected_revision: switch.expected_revision,
                            cutover: switch.cutover,
                        },
                        &by,
                    )
                    .await
            }
        }
    }

    async fn intended(&self, switch: &Switch) -> Result<Graph, RuntimeFailure> {
        let plugins = &self.cloud.plugins;
        let conflict = |actual| {
            RuntimeFailure::Component(acloud_core::plugins::ComponentError::Conflict {
                expected: switch.expected_revision,
                actual,
            })
        };
        let (revision, graph) = match &switch.target {
            Target::Artifacts(artifacts) => {
                let plan = plugins
                    .generations
                    .plan(DEFAULT_COMPONENT_SCOPE, artifacts)
                    .await?;
                (plan.revision, plan.graph)
            }
            Target::Earlier(generation) => {
                let earlier = plugins
                    .generations
                    .find(DEFAULT_COMPONENT_SCOPE, *generation)
                    .await?
                    .ok_or(acloud_core::plugins::ComponentError::UnknownGeneration {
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
        let generation = self
            .cloud
            .plugins
            .generations
            .find(DEFAULT_COMPONENT_SCOPE, number)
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
        let preparing = named(|plugin| plugin.is_preparing);
        let exporting = |interface: &str| {
            prepared
                .iter()
                .filter(|plugin| plugin.shape.export(interface).is_some())
                .map(|plugin| plugin.plugin.as_str().to_owned())
                .collect()
        };
        let http_plugins = exporting(HANDLER_INTERFACE);
        let page_plugins = exporting(PAGE_INTERFACE);
        let permanent = exporting(PART);
        let works_without = missing_peers(&prepared);
        let serve_plugins = exporting(SERVE_INTERFACE);
        let shell_plugins = exporting(SHELL_INTERFACE);
        Ok(Serving {
            number,
            id,
            works_without,
            http_plugins,
            page_plugins,
            permanent,
            digests: graph
                .order
                .iter()
                .map(|member| (member.plugin.clone(), member.digest.clone()))
                .collect(),
            serve_plugins,
            shell_plugins,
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
        let plugins = &self.cloud.plugins;
        let active = plugins.generations.active(DEFAULT_COMPONENT_SCOPE).await?;
        let number = active.as_ref().map(|generation| generation.generation);
        let serving = self
            .serving
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|serving| serving.number);
        Ok(Status {
            revision: plugins
                .generations
                .revision(DEFAULT_COMPONENT_SCOPE)
                .await?,
            failure: self
                .refusal()
                .filter(|refusal| Some(refusal.number) == number)
                .map(|refusal| refusal.reason),
            retained: plugins.generations.numbers(DEFAULT_COMPONENT_SCOPE).await?,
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

fn edge(bound: &acloud_core::plugins::BoundEdge) -> Edge {
    Edge {
        consumer: PluginId::new(bound.consumer.as_str()),
        interface: bound.interface.clone(),
        provider: PluginId::new(bound.provider.as_str()),
        export: bound.export.clone(),
    }
}
