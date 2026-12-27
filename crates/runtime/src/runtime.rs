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
    auth::EntryRequest,
    error::{Error, Result},
    execute::Target,
    frame::{Chain, Frame},
    generation::{Artifact, GenerationData, GenerationSpec, LeftOut, Member, PreparedPlugin},
    handled::{Answered, Arguments},
    platform::{Lent, Naming},
    pool::{Lease, Pool, Probe},
    ready::{Handed, Shelf},
    recording::Recording,
    shape::incompatible,
    state::Core,
    types::{Caller, Digest, GenerationId, PluginId},
    values,
};

mod accept;
mod start;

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
    pub block: Option<Vec<u8>>,
    pub fuel_used: u64,
    pub lent: Option<Lent>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub generations: usize,
    pub loaded_workloads: usize,
    pub compilations: u64,
    pub compiled_in_server: u64,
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
    ready: Option<Arc<Shelf>>,
    handed: Arc<Handed>,
    generations: Mutex<HashMap<GenerationId, Active>>,
}

impl Runtime {
    pub async fn prepare(&self, spec: GenerationSpec) -> Result<Vec<PreparedPlugin>> {
        let mut members = HashMap::new();
        let mut leases = Vec::new();
        let mut prepared = Vec::new();
        let mut left_out = HashSet::new();
        let start = self.ready.as_ref().map(|shelf| shelf.start());
        for artifact in spec.artifacts {
            let plugin = artifact.plugin.clone();
            let is_kept = spec.kept.contains(&plugin);
            let until = start.filter(|_| is_kept);
            let (shown, lease) = self.taken(artifact, is_kept, until).await?;
            prepared.push(shown);
            let Some(lease) = lease else {
                left_out.insert(plugin);
                continue;
            };
            let member = Member {
                digest: lease.digest().clone(),
                loaded: lease.loaded.clone(),
            };
            leases.push(lease);
            if members.insert(plugin.clone(), member).is_some() {
                return Err(incompatible(format!("{plugin} appears twice")));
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
        self.invoke_naming(call, budget, cancel, None).await
    }

    pub async fn invoke_naming(
        &self,
        call: Call,
        budget: Budget,
        cancel: CancellationToken,
        naming: Option<Naming>,
    ) -> Result<Reply> {
        self.accept_and_run(call, None, budget, cancel, naming)
            .await
    }

    pub async fn invoke_carrying(
        &self,
        call: Call,
        block: Option<Vec<u8>>,
        budget: Budget,
        cancel: CancellationToken,
        naming: Option<Naming>,
    ) -> Result<Reply> {
        self.accept_and_run(call, Some(block), budget, cancel, naming)
            .await
    }

    async fn accept_and_run(
        &self,
        call: Call,
        carried: Option<Option<Vec<u8>>>,
        budget: Budget,
        cancel: CancellationToken,
        naming: Option<Naming>,
    ) -> Result<Reply> {
        let timeout = budget.timeout.min(self.core.limits.max_timeout);
        let fuel = budget.fuel.min(self.core.limits.max_fuel);
        let deadline = Instant::now() + timeout;
        let admitted = self.admit(&call.generation);
        let entry = entry_request(admitted.as_ref().ok(), &call);
        let mut recording = Recording::new(self.core.audit.clone(), deadline, entry);
        let accepted = admitted.and_then(|admitted| {
            let block = carried.as_ref().and_then(Option::as_deref);
            self.accept(&admitted, &call, block, budget.value_bytes)?;
            Ok(admitted)
        });
        let outcome = match accepted {
            Err(refused) => Err(refused),
            Ok(admitted) => {
                let run = self.run(
                    &admitted,
                    &mut recording,
                    (call, carried.as_ref().map(Option::as_deref)),
                    deadline,
                    (fuel, budget.value_bytes, naming),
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

    async fn run(
        &self,
        admitted: &Admitted,
        recording: &mut Recording<EntryRequest>,
        (call, carried): (Call, Option<Option<&[u8]>>),
        deadline: Instant,
        (fuel, value_bytes, naming): (u64, Option<usize>, Option<Naming>),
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
        let memory = self.core.shares.of(&call.plugin);
        let chain = Chain::new(call.caller, admitted.data.clone(), deadline, memory);
        let chain = Arc::new(chain.with_files(call.files));
        let frame = Frame::root(chain, call.plugin, member.digest.clone());
        let target = Target {
            loaded: &member.loaded,
            export: &call.interface,
            function: &call.function,
            limits: &self.crossing(value_bytes),
        };
        let arguments = match carried {
            Some(block) => Arguments::Handled(&call.args, block),
            None => Arguments::Values(&call.args),
        };
        let (outcome, lent, remaining) = self
            .core
            .execute(frame, target, arguments, fuel, naming)
            .await;
        recording.fuel_used = fuel.saturating_sub(remaining);
        let Answered { results, block } = outcome?;
        let beside = block.as_ref().map_or(0, Vec::len);
        values::check_with(&results, beside, &self.crossing(value_bytes))?;
        Ok(Reply {
            results,
            block,
            fuel_used: recording.fuel_used,
            lent,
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
            compiled_in_server: self.handed.compiled_in_server(),
            running_calls: self.core.gate.running(),
            queued_calls: self.core.gate.queued(),
            live_stores: self.core.live_stores(),
        }
    }

    async fn taken(
        &self,
        artifact: Artifact,
        is_kept: bool,
        until: Option<Instant>,
    ) -> Result<(PreparedPlugin, Option<Lease>)> {
        let Artifact {
            plugin,
            digest,
            bytes,
        } = artifact;
        let wanted = self.ready.as_ref().map(|shelf| shelf.wanted(&bytes));
        match self.pool.acquire(&digest, bytes, until).await {
            Ok(lease) => {
                let shown = PreparedPlugin {
                    plugin,
                    digest,
                    shape: lease.loaded.shape.clone(),
                    works_without: Vec::new(),
                    left_out: None,
                };
                Ok((shown, Some(lease)))
            }
            Err(error) => {
                let why = match (&error, wanted) {
                    (Error::NotNow(_), Some(wanted)) => LeftOut::Preparing(wanted),
                    (Error::Outdated(_), _) => LeftOut::Outdated,
                    (Error::Incompatible(_) | Error::NotNow(_), _) => LeftOut::Refused,
                    _ => return Err(refused(&plugin, error)),
                };
                if is_kept {
                    Ok((PreparedPlugin::left_out(plugin, digest, why), None))
                } else {
                    Err(refused(&plugin, error))
                }
            }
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
