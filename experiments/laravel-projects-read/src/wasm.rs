use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use bytes::Bytes;
use wash_runtime::{
    engine::{
        Engine,
        ctx::{ActiveCtx, SharedCtx, extract_active_ctx},
        workload::{ResolvedWorkload, WorkloadItem},
    },
    host::{Host, HostApi, HostBuilder, http::NullServer},
    plugin::{HostPlugin, WitInterfaces},
    types::{Component, LocalResources, Workload, WorkloadStartRequest, WorkloadState},
    wit::{WitInterface, WitWorld},
};

mod bindings {
    wasmtime::component::bindgen!({
        world: "native-consumer",
        path: "wit",
        imports: { default: async | trappable },
    });
}
use bindings::acloud::projects_read::lookup::{IssueSummary, ReadError};

const ID: &str = "acloud-projects-typed-read";
const INTERFACE: &str = "acloud:projects-read/lookup@0.2.0";

#[derive(Default)]
pub struct CallProgress {
    cancelled: AtomicBool,
    read_completed: AtomicBool,
    released: AtomicBool,
    wake: tokio::sync::Notify,
}

impl CallProgress {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.wake.notify_one();
    }

    pub fn read_completed(&self) -> bool {
        self.read_completed.load(Ordering::Acquire)
    }

    pub fn released(&self) -> bool {
        self.released.load(Ordering::Acquire)
    }

    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

pub struct CallBudget {
    pub fuel: u64,
    pub duration: Duration,
    pub sample_rounds: u32,
    pub progress: Arc<CallProgress>,
}

impl Default for CallBudget {
    fn default() -> Self {
        Self {
            fuel: 1_000_000,
            duration: Duration::from_secs(2),
            sample_rounds: 0,
            progress: Arc::default(),
        }
    }
}

#[derive(Clone)]
struct Actor {
    account: i64,
    zone: &'static str,
    deadline: Instant,
    progress: Arc<CallProgress>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct CallKey {
    store: Arc<str>,
    workload: Arc<str>,
    component: Arc<str>,
}

impl From<&wash_runtime::engine::ctx::Ctx> for CallKey {
    fn from(ctx: &wash_runtime::engine::ctx::Ctx) -> Self {
        Self {
            store: ctx.store_id.clone(),
            workload: ctx.workload_id.clone(),
            component: ctx.component_id.clone(),
        }
    }
}

type Target = (ResolvedWorkload, String);

struct ProjectHost {
    reader: crate::ProjectsRead,
    callers: Mutex<HashMap<CallKey, Actor>>,
    target: Mutex<Option<Target>>,
}

struct ScopedCaller<'a> {
    owners: &'a Mutex<HashMap<CallKey, Actor>>,
    key: CallKey,
}

impl Drop for ScopedCaller<'_> {
    fn drop(&mut self) {
        let actor = self
            .owners
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.key);
        if let Some(actor) = actor {
            actor.progress.released.store(true, Ordering::Release);
        }
    }
}

impl ProjectHost {
    fn take_target(&self) -> Result<Option<Target>> {
        Ok(self
            .target
            .lock()
            .map_err(|_| anyhow::anyhow!("target registry unavailable"))?
            .take())
    }

    fn enter(&self, key: CallKey, caller: Actor) -> Result<ScopedCaller<'_>> {
        let mut owners = self
            .callers
            .lock()
            .map_err(|_| anyhow::anyhow!("caller registry unavailable"))?;
        match owners.entry(key.clone()) {
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(caller);
            }
            std::collections::hash_map::Entry::Occupied(_) => {
                anyhow::bail!("store already has a caller")
            }
        }
        Ok(ScopedCaller {
            owners: &self.callers,
            key,
        })
    }
}

impl bindings::acloud::projects_read::lookup::Host for ActiveCtx<'_> {
    async fn read_issue(
        &mut self,
        key: String,
    ) -> wasmtime::Result<Result<IssueSummary, ReadError>> {
        let plugin = self.try_get_plugin::<ProjectHost>(ID)?;
        let caller = plugin
            .callers
            .lock()
            .map_err(|_| wasmtime::format_err!("caller registry unavailable"))?
            .get(&CallKey::from(&*self.ctx))
            .cloned();
        let Some(caller) = caller else {
            return Ok(Err(ReadError::Denied));
        };
        let remaining = caller.deadline.saturating_duration_since(Instant::now());
        if caller.progress.cancelled() || remaining.is_zero() {
            return Err(wasmtime::format_err!("Projects call expired or cancelled"));
        }
        let query = plugin.reader.read_issue_from_host(
            caller.account,
            "projects-read-canary",
            Some(caller.zone),
            None,
            &key,
        );
        let answer = tokio::select! {
            biased;
            () = caller.progress.wake.notified() => {
                return Err(wasmtime::format_err!("Projects call cancelled"));
            }
            outcome = tokio::time::timeout(remaining, query) => {
                outcome.map_err(|_| wasmtime::format_err!("Projects service deadline elapsed"))?
            }
        };
        caller
            .progress
            .read_completed
            .store(true, Ordering::Release);
        match answer {
            Ok(issue) => Ok(Ok(IssueSummary {
                key: issue.key,
                summary: issue.summary,
                resolved: issue.resolved,
            })),
            Err(crate::ReadError::Denied) => Ok(Err(ReadError::Denied)),
            Err(crate::ReadError::NotFound) => Ok(Err(ReadError::NotFound)),
            Err(crate::ReadError::Internal(_)) => {
                Err(wasmtime::format_err!("Projects service read failed"))
            }
        }
    }
}

#[async_trait::async_trait]
impl HostPlugin for ProjectHost {
    fn id(&self) -> &'static str {
        ID
    }

    fn world(&self) -> WitWorld {
        WitWorld {
            imports: HashSet::from([WitInterface::from("acloud:projects-read/lookup")]),
            ..Default::default()
        }
    }

    async fn on_workload_item_bind<'a>(
        &self,
        item: &mut WorkloadItem<'a>,
        interfaces: WitInterfaces<'_>,
    ) -> Result<()> {
        ensure!(
            interfaces.contains("acloud", "projects-read", &["lookup"]),
            "wrong Projects interface"
        );
        bindings::acloud::projects_read::lookup::add_to_linker::<_, SharedCtx>(
            item.linker()?,
            extract_active_ctx,
        )?;
        Ok(())
    }

    async fn on_workload_resolved(
        &self,
        workload: &ResolvedWorkload,
        component_id: &str,
    ) -> Result<()> {
        let mut target = self
            .target
            .lock()
            .map_err(|_| anyhow::anyhow!("target registry unavailable"))?;
        ensure!(target.is_none(), "multiple callers bound to fixture plugin");
        *target = Some((workload.clone(), component_id.to_string()));
        Ok(())
    }
}

#[derive(Clone)]
pub struct WasmProjects {
    host: Arc<Host>,
    plugin: Arc<ProjectHost>,
    target: Target,
}

impl WasmProjects {
    pub async fn read(&self, account: i64, zone: &'static str, key: &str) -> Result<(u16, Bytes)> {
        self.read_bounded(account, zone, key, CallBudget::default())
            .await
    }

    pub async fn read_bounded(
        &self,
        account: i64,
        zone: &'static str,
        key: &str,
        budget: CallBudget,
    ) -> Result<(u16, Bytes)> {
        if key.is_empty()
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Ok((404, Bytes::new()));
        }
        let (workload, component_id) = &self.target;
        let component_map = workload.components();
        let pre = component_map
            .read()
            .await
            .get(component_id.as_str())
            .context("bound component not found")?
            .pre_instantiate_ref()?;
        let deadline = Instant::now() + budget.duration;
        let mut store = workload.new_store(component_id).await?;
        store.set_fuel(budget.fuel)?;
        store.set_epoch_deadline(1);
        let progress = Arc::clone(&budget.progress);
        store.epoch_deadline_callback(move |_| {
            Ok(if progress.cancelled() || Instant::now() >= deadline {
                wasmtime::UpdateDeadline::Interrupt
            } else {
                wasmtime::UpdateDeadline::Yield(1)
            })
        });
        let _authorized = self.plugin.enter(
            CallKey::from(&store.data().active_ctx),
            Actor {
                account,
                zone,
                deadline,
                progress: budget.progress,
            },
        )?;
        let instance = pre.instantiate_async(&mut store).await?;
        let read =
            instance.get_typed_func::<(String, u32), ((u16, String),)>(&mut store, "summarize")?;
        let ((status, body),) = read
            .call_async(&mut store, (key.to_owned(), budget.sample_rounds))
            .await?;
        Ok((status, Bytes::from(body)))
    }

    pub async fn start(reader: crate::ProjectsRead, consumer: Vec<u8>) -> Result<Self> {
        let plugin = Arc::new(ProjectHost {
            reader,
            callers: Mutex::default(),
            target: Mutex::default(),
        });
        let host = HostBuilder::new()
            .with_engine(Engine::builder().with_fuel_consumption(true).build()?)
            .with_http_handler(Arc::new(NullServer::default()))
            .with_plugin(plugin.clone())?
            .build()?
            .start()
            .await?;
        let result = async {
            let started = host
                .workload_start(WorkloadStartRequest {
                    workload_id: "native-projects".into(),
                    workload: Workload {
                        namespace: "acloud-experiment".into(),
                        name: "native-projects".into(),
                        owner: None,
                        annotations: Default::default(),
                        service: None,
                        components: vec![Component {
                            name: "consumer".into(),
                            bytes: consumer.into(),
                            pool_size: 0,
                            max_invocations: 1,
                            max_concurrency: 1,
                            local_resources: LocalResources {
                                memory_limit_mb: 64,
                                ..Default::default()
                            },
                            ..Default::default()
                        }],
                        host_interfaces: vec![WitInterface::from(INTERFACE)],
                        volumes: Vec::new(),
                        plugin_secrets: Vec::new(),
                    },
                })
                .await?
                .workload_status;
            ensure!(
                started.workload_state == WorkloadState::Running,
                "native workload not running: {started:?}"
            );
            let target = plugin.take_target()?.context("consumer is not bound")?;
            Ok(target)
        }
        .await;
        match result {
            Ok(target) => Ok(Self {
                host,
                plugin,
                target,
            }),
            Err(error) => {
                let _ = plugin.take_target();
                let _ = host.stop().await;
                Err(error)
            }
        }
    }

    pub async fn stop(self) -> Result<()> {
        self.host.stop().await
    }
}
