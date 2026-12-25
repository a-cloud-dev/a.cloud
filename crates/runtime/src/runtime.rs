mod permanent;

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use tokio::time::Instant;
use tokio_util::{
    sync::CancellationToken, task::TaskTracker, task::task_tracker::TaskTrackerToken,
};
use wash_runtime::host::Host;
use wasmtime::component::Val;

use crate::{
    audit::AuditSink,
    auth::{Authorizer, EntryRequest},
    broker::BrokerPlugin,
    engine,
    error::{Error, Result},
    execute::Target,
    frame::{Chain, Frame},
    generation::{GenerationData, GenerationSpec, Member, PreparedPlugin},
    limits::Limits,
    load::Loader,
    platform::PlatformProvider,
    pool::{Lease, Pool, Probe},
    recording::Recording,
    shape::incompatible,
    state::Core,
    types::{Caller, Digest, GenerationId, PluginId},
    values,
};

#[derive(Clone, Debug)]
pub struct Call {
    pub generation: GenerationId,
    pub plugin: PluginId,
    pub interface: String,
    pub function: String,
    pub args: Vec<Val>,
    pub caller: Caller,
    pub files: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub timeout: Duration,
    pub fuel: u64,
    pub value_bytes: Option<usize>,
}

#[derive(Debug, PartialEq)]
pub struct Reply {
    pub results: Vec<Val>,
    pub fuel_used: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub generations: usize,
    pub loaded_workloads: usize,
    pub compilations: u64,
    pub running_calls: usize,
    pub queued_calls: usize,
    pub live_stores: usize,
}

struct Active {
    data: Arc<GenerationData>,
    tracker: TaskTracker,
    leases: Vec<Lease>,
}

struct Admitted {
    data: Arc<GenerationData>,
    _running: TaskTrackerToken,
}

pub struct Runtime {
    core: Arc<Core>,
    pool: Arc<Pool>,
    host: Arc<Host>,
    generations: Mutex<HashMap<GenerationId, Active>>,
}

impl Runtime {
    pub async fn start(
        limits: Limits,
        authorizer: Arc<dyn Authorizer>,
        audit: Arc<dyn AuditSink>,
    ) -> Result<Self> {
        Self::launch(limits, authorizer, audit, None).await
    }

    pub async fn start_with_platform(
        limits: Limits,
        authorizer: Arc<dyn Authorizer>,
        audit: Arc<dyn AuditSink>,
        platform: Arc<dyn PlatformProvider>,
    ) -> Result<Self> {
        Self::launch(limits, authorizer, audit, Some(platform)).await
    }

    async fn launch(
        limits: Limits,
        authorizer: Arc<dyn Authorizer>,
        audit: Arc<dyn AuditSink>,
        platform: Option<Arc<dyn PlatformProvider>>,
    ) -> Result<Self> {
        let core = Arc::new(Core::new(
            limits.clone(),
            authorizer,
            audit,
            platform.clone(),
        ));
        let plugin = Arc::new(BrokerPlugin::new(&core));
        let host = engine::host(&limits, plugin.clone()).await?;
        let pool = Pool::new(Loader {
            host: host.clone(),
            plugin,
            limits,
            platform,
        });
        Ok(Self {
            core,
            pool,
            host,
            generations: Mutex::default(),
        })
    }

    pub async fn prepare(&self, spec: GenerationSpec) -> Result<Vec<PreparedPlugin>> {
        let mut members = HashMap::new();
        let mut leases = Vec::new();
        let mut prepared = Vec::new();
        let mut left_out = HashSet::new();
        for artifact in spec.artifacts {
            let lease = match self.pool.acquire(&artifact.digest, artifact.bytes).await {
                Ok(lease) => lease,
                Err(Error::Incompatible(_) | Error::Outdated(_))
                    if spec.kept.contains(&artifact.plugin) =>
                {
                    left_out.insert(artifact.plugin.clone());
                    prepared.push(PreparedPlugin::left_out(artifact.plugin, artifact.digest));
                    continue;
                }
                Err(error) => return Err(refused(&artifact.plugin, error)),
            };
            prepared.push(PreparedPlugin {
                plugin: artifact.plugin.clone(),
                digest: artifact.digest.clone(),
                shape: lease.loaded.shape.clone(),
                works_without: Vec::new(),
                is_left_out: false,
            });
            let member = Member {
                digest: artifact.digest,
                loaded: lease.loaded.clone(),
            };
            leases.push(lease);
            if members.insert(artifact.plugin.clone(), member).is_some() {
                return Err(incompatible(format!("{} appears twice", artifact.plugin)));
            }
        }
        let data = Arc::new(GenerationData::link(
            spec.id.clone(),
            (members, left_out),
            spec.edges,
            &spec.unbound,
            &spec.optional,
        )?);
        for plugin in &mut prepared {
            plugin.works_without = data.works_without(&plugin.plugin);
        }
        let mut generations = self.generations();
        if generations.contains_key(&spec.id) {
            return Err(incompatible(format!("generation {} exists", spec.id)));
        }
        generations.insert(
            spec.id,
            Active {
                data,
                tracker: TaskTracker::new(),
                leases,
            },
        );
        Ok(prepared)
    }

    pub async fn invoke(
        &self,
        call: Call,
        budget: Budget,
        cancel: CancellationToken,
    ) -> Result<Reply> {
        let timeout = budget.timeout.min(self.core.limits.max_timeout);
        let fuel = budget.fuel.min(self.core.limits.max_fuel);
        let deadline = Instant::now() + timeout;
        let admitted = self.admit(&call.generation);
        let entry = entry_request(admitted.as_ref().ok(), &call);
        let mut recording = Recording::new(self.core.audit.clone(), deadline, entry);
        let accepted = admitted.and_then(|admitted| {
            self.accept(&admitted, &call, budget.value_bytes)?;
            Ok(admitted)
        });
        let outcome = match accepted {
            Err(refused) => Err(refused),
            Ok(admitted) => {
                let run = self.run(
                    &admitted,
                    &mut recording,
                    call,
                    deadline,
                    (fuel, budget.value_bytes),
                );
                tokio::select! {
                    biased;
                    () = cancel.cancelled() => Err(Error::Cancelled),
                    result = tokio::time::timeout_at(deadline, run) => {
                        result.unwrap_or(Err(Error::Deadline))
                    }
                }
            }
        };
        recording.finish(outcome.as_ref().map(|_| ()).map_err(Error::clone));
        outcome
    }

    fn crossing(&self, value_bytes: Option<usize>) -> Limits {
        Limits {
            max_value_bytes: value_bytes.unwrap_or(self.core.limits.max_value_bytes),
            ..self.core.limits.clone()
        }
    }

    fn accept(&self, admitted: &Admitted, call: &Call, value_bytes: Option<usize>) -> Result<()> {
        let member = admitted
            .data
            .members
            .get(&call.plugin)
            .ok_or_else(|| Error::Unavailable(format!("{} is not active", call.plugin)))?;
        let signature = member
            .loaded
            .shape
            .export(&call.interface)
            .and_then(|found| found.functions.get(&call.function))
            .ok_or_else(|| incompatible("function is not exported"))?;
        if signature.params.len() != call.args.len() {
            return Err(incompatible("argument count differs"));
        }
        values::check(&call.args, &self.crossing(value_bytes))?;
        Ok(())
    }

    async fn run(
        &self,
        admitted: &Admitted,
        recording: &mut Recording<EntryRequest>,
        call: Call,
        deadline: Instant,
        (fuel, value_bytes): (u64, Option<usize>),
    ) -> Result<Reply> {
        let _permit = self
            .core
            .gate
            .enter(&call.caller.tenant, &call.plugin)
            .await?;
        let entry = &recording.subject;
        self.core
            .authorizer
            .authorize_entry(entry)
            .await
            .map_err(|denial| Error::Denied(denial.reason))?;
        let member = admitted
            .data
            .members
            .get(&entry.plugin)
            .ok_or_else(|| Error::Unavailable(format!("{} is not active", entry.plugin)))?;
        let chain = Arc::new(
            Chain::new(call.caller, admitted.data.clone(), deadline).with_files(call.files),
        );
        let frame = Frame::root(chain, call.plugin, member.digest.clone());
        let target = Target {
            loaded: &member.loaded,
            export: &call.interface,
            function: &call.function,
            limits: &self.crossing(value_bytes),
        };
        let (outcome, remaining) = self.core.execute(frame, target, &call.args, fuel).await;
        recording.fuel_used = fuel.saturating_sub(remaining);
        let results = outcome?;
        values::check(&results, &self.crossing(value_bytes))?;
        Ok(Reply {
            results,
            fuel_used: recording.fuel_used,
        })
    }

    pub async fn retire(&self, generation: &GenerationId) -> Result<()> {
        let active = self
            .generations()
            .remove(generation)
            .ok_or_else(|| unknown(generation))?;
        active.tracker.close();
        active.tracker.wait().await;
        drop(active.data);
        for lease in active.leases {
            lease.release().await;
        }
        Ok(())
    }

    pub async fn shutdown(self) -> Result<()> {
        let ids: Vec<GenerationId> = self.generations().keys().cloned().collect();
        for id in ids {
            self.retire(&id).await?;
        }
        self.host
            .clone()
            .stop()
            .await
            .map_err(|error| Error::Unavailable(format!("{error:#}")))
    }

    pub fn stats(&self) -> Stats {
        Stats {
            generations: self.generations().len(),
            loaded_workloads: self.pool.loaded(),
            compilations: self.pool.compilations(),
            running_calls: self.core.gate.running(),
            queued_calls: self.core.gate.queued(),
            live_stores: self.core.live_stores(),
        }
    }

    pub fn probe(&self, digest: &Digest) -> Option<Probe> {
        self.pool.probe(digest)
    }

    fn admit(&self, generation: &GenerationId) -> Result<Admitted> {
        let generations = self.generations();
        let active = generations
            .get(generation)
            .ok_or_else(|| unknown(generation))?;
        Ok(Admitted {
            data: active.data.clone(),
            _running: active.tracker.token(),
        })
    }

    fn generations(&self) -> MutexGuard<'_, HashMap<GenerationId, Active>> {
        self.generations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

fn refused(plugin: &PluginId, error: Error) -> Error {
    match error {
        Error::Outdated(reason) => Error::NeedsUpdate {
            plugin: plugin.as_str().to_owned(),
            reason,
        },
        Error::Incompatible(reason) => incompatible(format!("{plugin}: {reason}")),
        other => other,
    }
}

fn entry_request(admitted: Option<&Admitted>, call: &Call) -> EntryRequest {
    let digest = admitted
        .and_then(|found| found.data.members.get(&call.plugin))
        .map_or_else(|| Digest::new(""), |member| member.digest.clone());
    EntryRequest {
        caller: call.caller.clone(),
        generation: call.generation.clone(),
        plugin: call.plugin.clone(),
        digest,
        interface: call.interface.clone(),
        function: call.function.clone(),
    }
}

fn unknown(generation: &GenerationId) -> Error {
    Error::Unavailable(format!("generation {generation} is not active"))
}
