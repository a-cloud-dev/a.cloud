use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, ensure};
use bytes::Bytes;
use http_body_util::{BodyExt, Empty};
use tokio::sync::Barrier;
use wash_runtime::{
    engine::{
        Engine,
        ctx::{ActiveCtx, SharedCtx, extract_active_ctx},
        workload::{ResolvedWorkload, WorkloadItem},
    },
    host::{
        HostApi, HostBuilder,
        http::{NullServer, handle_component_request},
    },
    observability::Meters,
    plugin::{HostPlugin, WitInterfaces},
    types::{Component, LocalResources, Workload, WorkloadStartRequest, WorkloadState},
    wit::{WitInterface, WitWorld},
};

mod bindings {
    wasmtime::component::bindgen!({
        world: "native-consumer",
        path: "wit-native",
        imports: { default: async | trappable },
    });
}
use bindings::suite_fixture::projects_read::lookup::{IssueSummary, ReadError};

const ID: &str = "acloud-projects-typed-read";
const INTERFACE: &str = "suite-fixture:projects-read/lookup@0.1.0";

#[derive(Clone, Copy)]
struct Caller {
    account: u32,
    approved: bool,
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

#[derive(Default)]
struct ProjectsRead {
    callers: Mutex<HashMap<CallKey, Caller>>,
    target: Mutex<Option<Target>>,
}

struct ScopedCaller<'a> {
    owners: &'a Mutex<HashMap<CallKey, Caller>>,
    key: CallKey,
}

impl Drop for ScopedCaller<'_> {
    fn drop(&mut self) {
        self.owners
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.key);
    }
}

impl ProjectsRead {
    fn take_target(&self) -> Result<Option<Target>> {
        Ok(self
            .target
            .lock()
            .map_err(|_| anyhow::anyhow!("target registry unavailable"))?
            .take())
    }

    fn enter(&self, key: CallKey, caller: Caller) -> Result<ScopedCaller<'_>> {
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

impl bindings::suite_fixture::projects_read::lookup::Host for ActiveCtx<'_> {
    async fn read_issue(&mut self, id: u32) -> wasmtime::Result<Result<IssueSummary, ReadError>> {
        let plugin = self.try_get_plugin::<ProjectsRead>(ID)?;
        let caller = plugin
            .callers
            .lock()
            .map_err(|_| wasmtime::format_err!("caller registry unavailable"))?
            .get(&CallKey::from(&*self.ctx))
            .copied();
        let Some(Caller {
            account: 42,
            approved: true,
        }) = caller
        else {
            return Ok(Err(ReadError::Denied));
        };
        if id != 7 {
            return Ok(Err(ReadError::NotFound));
        }
        Ok(Ok(IssueSummary {
            id,
            title: "Native Projects callback".into(),
        }))
    }
}

#[async_trait::async_trait]
impl HostPlugin for ProjectsRead {
    fn id(&self) -> &'static str {
        ID
    }

    fn world(&self) -> WitWorld {
        WitWorld {
            imports: HashSet::from([WitInterface::from("suite-fixture:projects-read/lookup")]),
            ..Default::default()
        }
    }

    async fn on_workload_item_bind<'a>(
        &self,
        item: &mut WorkloadItem<'a>,
        interfaces: WitInterfaces<'_>,
    ) -> Result<()> {
        ensure!(
            interfaces.contains("suite-fixture", "projects-read", &["lookup"]),
            "wrong Projects interface"
        );
        bindings::suite_fixture::projects_read::lookup::add_to_linker::<_, SharedCtx>(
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

async fn get(
    plugin: &ProjectsRead,
    target: &Target,
    ready: Option<&Barrier>,
    caller: Option<Caller>,
    id: u32,
) -> Result<(u16, Bytes)> {
    let (workload, component_id) = target;
    let component_map = workload.components();
    let pre = component_map
        .read()
        .await
        .get(component_id.as_str())
        .context("bound component not found")?
        .pre_instantiate_ref()?;
    let identity = workload.component_identity(component_id).await;
    let store = workload.new_store(component_id).await?;
    let authorized = caller
        .map(|caller| plugin.enter(CallKey::from(&store.data().active_ctx), caller))
        .transpose()?;
    if let Some(ready) = ready {
        ready.wait().await;
    }
    let request = http::Request::builder()
        .uri(format!("http://native-canary.invalid/{id}"))
        .body(
            Empty::<Bytes>::new()
                .map_err(|error| match error {})
                .boxed_unsync(),
        )?;
    let response =
        handle_component_request(store, pre, request, Meters::default().guest(), &identity).await?;
    let status = response.status().as_u16();
    let body = response.into_body().collect().await?.to_bytes();
    drop(authorized);
    Ok((status, body))
}

async fn check_cancelled_context(
    plugin: Arc<ProjectsRead>,
    target: Target,
    caller: Caller,
) -> Result<()> {
    let (ready, entered) = tokio::sync::oneshot::channel();
    let task = tokio::spawn({
        let plugin = plugin.clone();
        async move {
            let (workload, component_id) = target;
            let store = workload.new_store(&component_id).await?;
            let key = CallKey::from(&store.data().active_ctx);
            let _guard = plugin.enter(key.clone(), caller)?;
            ready
                .send(key)
                .map_err(|_| anyhow::anyhow!("cancellation observer disappeared"))?;
            std::future::pending::<()>().await;
            Ok::<_, anyhow::Error>(())
        }
    });
    let key = entered.await?;
    ensure!(
        plugin
            .callers
            .lock()
            .map_err(|_| anyhow::anyhow!("caller registry unavailable"))?
            .contains_key(&key),
        "test cancelled before its store context was installed"
    );
    task.abort();
    let outcome = task.await;
    ensure!(
        matches!(outcome, Err(ref error) if error.is_cancelled()),
        "scope failed without cancellation"
    );
    ensure!(
        !plugin
            .callers
            .lock()
            .map_err(|_| anyhow::anyhow!("caller registry unavailable"))?
            .contains_key(&key),
        "cancelled store context survived"
    );
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let consumer = std::fs::read(args.next().context("missing consumer .wasm path")?)?;
    ensure!(args.next().is_none(), "expected one fixture path");

    let plugin = Arc::new(ProjectsRead::default());
    let host = HostBuilder::new()
        .with_engine(Engine::builder().build()?)
        .with_http_handler(Arc::new(NullServer::default()))
        .with_plugin(plugin.clone())?
        .build()?
        .start()
        .await?;
    let result = async {
        let started = host.workload_start(WorkloadStartRequest {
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
                    local_resources: LocalResources { memory_limit_mb: 64, ..Default::default() },
                    ..Default::default()
                }],
                host_interfaces: vec![
                    WitInterface::from(INTERFACE),
                    WitInterface::from("wasi:http/incoming-handler"),
                ],
                volumes: Vec::new(),
                plugin_secrets: Vec::new(),
            },
        }).await?.workload_status;
        ensure!(started.workload_state == WorkloadState::Running, "native workload not running: {started:?}");
        let target = plugin.take_target()?.context("consumer is not bound")?;
        let allowed = Caller { account: 42, approved: true };
        let wrong_account = Caller { account: 19, approved: true };
        let missing_approval = Caller { account: 42, approved: false };
        let ready = Barrier::new(4);
        let (success, wrong, unapproved, absent) = tokio::try_join!(
            get(&plugin, &target, Some(&ready), Some(allowed), 7),
            get(&plugin, &target, Some(&ready), Some(wrong_account), 7),
            get(&plugin, &target, Some(&ready), Some(missing_approval), 7),
            get(&plugin, &target, Some(&ready), None, 7),
        )?;
        ensure!(success == (200, Bytes::from_static(b"7:Native Projects callback")), "wrong native response: {success:?}");
        for denied in [wrong, unapproved, absent] {
            ensure!(denied == (403, Bytes::new()), "authorization did not deny: {denied:?}");
        }
        ensure!(get(&plugin, &target, None, Some(allowed), 8).await?.0 == 404, "absent issue did not return 404");
        ensure!(plugin.callers.lock().map_err(|_| anyhow::anyhow!("caller registry unavailable"))?.is_empty(), "caller context leaked");
        check_cancelled_context(plugin.clone(), target, allowed).await?;
        println!("Native Projects WIT callback passed: four overlapping scopes, authorized read, three denials, absent issue, cancelled scope cleaned, no listener");
        Ok(())
    }.await;
    let pending_target = plugin.take_target().map(drop);
    let shutdown = host.stop().await;
    result.and(pending_target).and(shutdown)
}
