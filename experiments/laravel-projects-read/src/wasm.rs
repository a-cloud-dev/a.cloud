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
        guest_memory::GuestMemoryMode,
        host_memory::HostMemoryBudgets,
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

#[derive(Clone, Copy)]
enum Timing {
    LinkedLookup,
    StoreAndLease,
    Instantiate,
    ExportLookup,
    TypedTurn,
    AuthorizedRead,
    BytesOutput,
}

#[derive(Default)]
pub struct CallProgress {
    timings: Option<Mutex<[u128; 7]>>,
    cancelled: AtomicBool,
    read_completed: AtomicBool,
    released: AtomicBool,
    wake: tokio::sync::Notify,
}

impl CallProgress {
    pub fn profiled() -> Self {
        Self {
            timings: Some(Mutex::default()),
            ..Self::default()
        }
    }

    pub fn timings(&self) -> Option<[u128; 7]> {
        self.timings.as_ref()?.lock().ok().map(|values| *values)
    }

    fn timestamp(&self) -> Option<Instant> {
        self.timings.as_ref().map(|_| Instant::now())
    }

    fn record(&self, phase: Timing, start: Option<Instant>) {
        if let (Some(timings), Some(start)) = (&self.timings, start) {
            let elapsed = start.elapsed().as_nanos();
            if let Ok(mut values) = timings.lock() {
                values[phase as usize] += elapsed;
            }
        }
    }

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
        let started = caller.progress.timestamp();
        let answer = tokio::select! {
            biased;
            () = caller.progress.wake.notified() => {
                return Err(wasmtime::format_err!("Projects call cancelled"));
            }
            outcome = tokio::time::timeout(remaining, query) => {
                outcome.map_err(|_| wasmtime::format_err!("Projects service deadline elapsed"))?
            }
        };
        caller.progress.record(Timing::AuthorizedRead, started);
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
    engine: Engine,
    host: Arc<Host>,
    plugin: Arc<ProjectHost>,
    target: Target,
}

const PAGE_BYTES: u64 = 65_536;
const HEAP_PAGES: u32 = 64;
const HOST_PAGES: u64 = 96;

struct ScopedGuest<'a> {
    store: wasmtime::Store<SharedCtx>,
    instance: wasmtime::component::Instance,
    _caller: ScopedCaller<'a>,
    timings: Option<Arc<CallProgress>>,
}

impl ScopedGuest<'_> {
    async fn summarize(&mut self, key: &str, rounds: u32) -> Result<(u16, Bytes)> {
        let started = self
            .timings
            .as_ref()
            .and_then(|progress| progress.timestamp());
        let read = self
            .instance
            .get_typed_func::<(String, u32), ((u16, String),)>(&mut self.store, "summarize")?;
        if let Some(progress) = &self.timings {
            progress.record(Timing::ExportLookup, started);
        }
        let started = self
            .timings
            .as_ref()
            .and_then(|progress| progress.timestamp());
        let ((status, body),) = read
            .call_async(&mut self.store, (key.to_owned(), rounds))
            .await?;
        if let Some(progress) = &self.timings {
            progress.record(Timing::TypedTurn, started);
        }
        let started = self
            .timings
            .as_ref()
            .and_then(|progress| progress.timestamp());
        let response = (status, Bytes::from(body));
        if let Some(progress) = &self.timings {
            progress.record(Timing::BytesOutput, started);
        }
        Ok(response)
    }

    async fn pages(&mut self) -> Result<u32> {
        let size = self
            .instance
            .get_typed_func::<(), (u32,)>(&mut self.store, "allocated-pages")?;
        let (pages,) = size.call_async(&mut self.store, ()).await?;
        Ok(pages)
    }

    async fn grow(&mut self, pages: u32) -> Result<i32> {
        let grow = self
            .instance
            .get_typed_func::<(u32,), (i32,)>(&mut self.store, "sample-grow")?;
        let (previous,) = grow.call_async(&mut self.store, (pages,)).await?;
        Ok(previous)
    }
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
        let rounds = budget.sample_rounds;
        self.open_guest(account, zone, budget)
            .await?
            .summarize(key, rounds)
            .await
    }

    async fn open_guest(
        &self,
        account: i64,
        zone: &'static str,
        budget: CallBudget,
    ) -> Result<ScopedGuest<'_>> {
        let started = budget.progress.timestamp();
        let (workload, component_id) = &self.target;
        let component_map = workload.components();
        let pre = component_map
            .read()
            .await
            .get(component_id.as_str())
            .context("bound component not found")?
            .pre_instantiate_ref()?;
        budget.progress.record(Timing::LinkedLookup, started);
        let started = budget.progress.timestamp();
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
        let timings = budget
            .progress
            .timings
            .as_ref()
            .map(|_| Arc::clone(&budget.progress));
        let _authorized = self.plugin.enter(
            CallKey::from(&store.data().active_ctx),
            Actor {
                account,
                zone,
                deadline,
                progress: budget.progress,
            },
        )?;
        if let Some(progress) = &timings {
            progress.record(Timing::StoreAndLease, started);
        }
        let started = timings.as_ref().and_then(|progress| progress.timestamp());
        let instance = pre.instantiate_async(&mut store).await?;
        if let Some(progress) = &timings {
            progress.record(Timing::Instantiate, started);
        }
        Ok(ScopedGuest {
            store,
            instance,
            _caller: _authorized,
            timings,
        })
    }

    pub async fn verify_memory(&self, account: i64, key: &str) -> Result<()> {
        let budget = self.engine.guest_memory();
        ensure!(
            budget.in_use() == 0,
            "memory fixture starts with a live guest"
        );
        let mut first = self
            .open_guest(account, "vpn", CallBudget::default())
            .await?;
        ensure!(first.summarize(key, 0).await?.0 == 200);
        let first_pages = first.pages().await?;
        let to_ceiling = HEAP_PAGES
            .checked_sub(first_pages)
            .context("initial memory exceeds configured heap")?;
        ensure!(to_ceiling > 0 && first.grow(to_ceiling).await? == i32::try_from(first_pages)?);
        ensure!(first.grow(1).await? == -1 && first.pages().await? == HEAP_PAGES);
        ensure!(budget.in_use() == u64::from(HEAP_PAGES) * PAGE_BYTES);

        let mut second = self
            .open_guest(account, "vpn", CallBudget::default())
            .await?;
        ensure!(second.summarize(key, 0).await?.0 == 200);
        let second_pages = second.pages().await?;
        ensure!(second_pages < HEAP_PAGES);
        ensure!(budget.in_use() == u64::from(HEAP_PAGES + second_pages) * PAGE_BYTES);
        let second_growth = HEAP_PAGES - second_pages;
        let refused = budget.refused();
        ensure!(second.grow(second_growth).await? == -1 && second.pages().await? == second_pages);
        ensure!(
            budget.refused() > refused,
            "aggregate limiter did not record refusal"
        );

        drop(first);
        ensure!(budget.in_use() == u64::from(second_pages) * PAGE_BYTES);
        ensure!(second.grow(second_growth).await? == i32::try_from(second_pages)?);
        ensure!(second.pages().await? == HEAP_PAGES);
        drop(second);
        ensure!(
            budget.in_use() == 0,
            "wash budget still charged after store drop"
        );
        Ok(())
    }

    pub async fn start(reader: crate::ProjectsRead, consumer: Vec<u8>) -> Result<Self> {
        let plugin = Arc::new(ProjectHost {
            reader,
            callers: Mutex::default(),
            target: Mutex::default(),
        });
        let engine = Engine::builder()
            .with_fuel_consumption(true)
            .with_pooling_allocator(true)
            .with_guest_memory_mode(GuestMemoryMode::Enforce)
            .with_host_memory(HostMemoryBudgets {
                max_guest_memory: HOST_PAGES * PAGE_BYTES,
                default_heap_memory: u64::from(HEAP_PAGES) * PAGE_BYTES,
                max_memories: 4,
                core_instances: 16,
            })
            .build()?;
        let host = HostBuilder::new()
            .with_engine(engine.clone())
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
                engine,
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
