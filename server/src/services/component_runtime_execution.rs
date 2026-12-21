use std::{
    collections::HashMap,
    future::Future,
    num::NonZeroUsize,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use wash_runtime::{
    engine::{
        Engine, guest_memory::GuestMemoryMode, host_memory::HostMemoryBudgets,
        workload::ResolvedWorkload,
    },
    host::{
        Host, HostApi, HostBuilder,
        http::{HostEgress, HostHandler, NullServer},
    },
    types::{
        Component, LocalResources, Workload, WorkloadStartRequest, WorkloadState,
        WorkloadStatusRequest, WorkloadStopRequest,
    },
    wit::WitInterface,
};

use wasmtime_wasi_http::{
    WasiHttpView,
    p2::bindings::{ProxyPre, http::types::Scheme},
};

#[path = "component_runtime_shape.rs"]
mod shape;

const MAX_COMPONENT_BYTES: usize = 8 * 1024 * 1024;
const MAX_BODY_BYTES: usize = 256 * 1024;
const GUEST_FUEL: u64 = 20_000_000;
const CALL_TIMEOUT: Duration = Duration::from_secs(5);

type Target = (ResolvedWorkload, String);

#[derive(Default)]
struct InternalTrigger {
    null: NullServer,
    targets: Mutex<HashMap<String, Target>>,
}

#[async_trait::async_trait]
impl HostHandler for InternalTrigger {
    fn egress(&self) -> &dyn HostEgress {
        self.null.egress()
    }
    async fn start(&self) -> Result<()> {
        self.null.start().await
    }
    async fn stop(&self) -> Result<()> {
        self.null.stop().await
    }
    fn port(&self) -> u16 {
        self.null.port()
    }
    async fn on_workload_resolved(
        &self,
        workload: &ResolvedWorkload,
        component: &str,
    ) -> Result<()> {
        self.targets
            .lock()
            .map_err(|_| anyhow::anyhow!("target lock poisoned"))?
            .insert(workload.id().into(), (workload.clone(), component.into()));
        Ok(())
    }
    async fn on_workload_unbind(&self, id: &str) -> Result<()> {
        self.targets
            .lock()
            .map_err(|_| anyhow::anyhow!("target lock poisoned"))?
            .remove(id);
        Ok(())
    }
}

pub(crate) struct PreparedComponentBinding {
    provider: Bytes,
    consumer: Bytes,
    owner: Arc<()>,
}

pub(crate) struct ComponentRequest {
    pub(crate) method: http::Method,
    pub(crate) path: http::uri::PathAndQuery,
    pub(crate) body: Bytes,
}

pub(crate) struct ComponentResponse {
    pub(crate) status: http::StatusCode,
    pub(crate) body: Bytes,
}

pub(super) struct RuntimeHost {
    pub(super) host: Arc<Host>,
    engine: Engine,
    trigger: Arc<InternalTrigger>,
    owner: Arc<()>,
    sequence: AtomicU64,
    active: tokio::sync::Semaphore,
}

impl RuntimeHost {
    pub(super) async fn start() -> Result<Self> {
        let engine = Engine::builder()
            .with_fuel_consumption(true)
            .with_pooling_allocator(true)
            .with_host_memory(HostMemoryBudgets {
                max_guest_memory: 128 * 1024 * 1024,
                default_heap_memory: 64 * 1024 * 1024,
                max_memories: 16,
                core_instances: 64,
            })
            .with_guest_memory_mode(GuestMemoryMode::Enforce)
            .with_hostcall_fuel(NonZeroUsize::new(1024 * 1024).context("invalid host call limit")?)
            .build()?;
        let trigger = Arc::new(InternalTrigger::default());
        let host = HostBuilder::new()
            .with_engine(engine.clone())
            .with_http_handler(trigger.clone())
            .build()?
            .start()
            .await?;
        Ok(Self {
            host,
            engine,
            trigger,
            owner: Arc::new(()),
            sequence: AtomicU64::new(0),
            active: tokio::sync::Semaphore::new(2),
        })
    }

    pub(super) fn prepare(
        &self,
        provider: Bytes,
        consumer: Bytes,
        interface: &str,
    ) -> Result<PreparedComponentBinding> {
        let _slot = self
            .active
            .try_acquire()
            .context("component preparation is busy")?;
        ensure!(
            interface.contains(':')
                && interface.contains('/')
                && interface.contains('@')
                && !interface.starts_with("wasi:"),
            "expected versioned business interface"
        );
        let p = inspect(self.engine.inner(), &provider, None)?;
        let c = inspect(self.engine.inner(), &consumer, Some(interface))?;
        shape::verify_shape(self.engine.inner(), &p, &c, interface)?;
        ensure!(
            c.component_type()
                .exports(self.engine.inner())
                .any(
                    |(name, item)| standard_name(name) == Some("wasi:http/incoming-handler")
                        && matches!(
                            item.ty,
                            wasmtime::component::types::ComponentItem::ComponentInstance(_)
                        )
                ),
            "consumer has no supported internal request handler"
        );
        ensure!(
            !p.component_type()
                .exports(self.engine.inner())
                .any(|(name, _)| standard_name(name) == Some("wasi:http/incoming-handler")),
            "provider cannot also be a request handler"
        );
        Ok(PreparedComponentBinding {
            provider,
            consumer,
            owner: self.owner.clone(),
        })
    }

    pub(super) async fn invoke<F, Fut>(
        &self,
        binding: &PreparedComponentBinding,
        request: ComponentRequest,
        authorize: F,
        mut cancelled: tokio::sync::oneshot::Receiver<()>,
    ) -> Result<ComponentResponse>
    where
        F: Fn() -> Fut + Send + Sync,
        Fut: Future<Output = Result<()>> + Send,
    {
        ensure!(
            Arc::ptr_eq(&self.owner, &binding.owner),
            "binding belongs to another runtime"
        );
        ensure!(
            request.body.len() <= MAX_BODY_BYTES,
            "request exceeds limit"
        );
        ensure!(
            request.path.path().starts_with('/') && !request.path.path().starts_with("//"),
            "invalid internal request path"
        );
        let _slot = self
            .active
            .try_acquire()
            .context("component dispatch is busy")?;
        let id = self.next_id()?;
        let run = async {
            tokio::time::timeout(CALL_TIMEOUT, authorize())
                .await
                .context("component authorization deadline exceeded")??;
            self.start_pair(&id, binding).await?;
            tokio::time::timeout(CALL_TIMEOUT, async {
                authorize().await?;
                self.request(&id, request).await
            })
            .await
            .context("component request deadline exceeded")?
        };
        let result = tokio::select! {
            biased;
            _ = &mut cancelled => Err(anyhow::anyhow!("component request cancelled")),
            result = tokio::time::timeout(Duration::from_secs(20), run) => {
                result.context("component dispatch deadline exceeded").and_then(|result| result)
            }
        };
        self.cleanup(&id).await?;
        result
    }

    pub(super) async fn preflight(&self, binding: &PreparedComponentBinding) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &binding.owner),
            "binding belongs to another runtime"
        );
        let _slot = self
            .active
            .try_acquire()
            .context("component dispatch is busy")?;
        let id = self.next_id()?;
        let result = tokio::time::timeout(Duration::from_secs(20), self.start_pair(&id, binding))
            .await
            .context("component link rehearsal deadline exceeded")
            .and_then(|result| result);
        self.cleanup(&id).await?;
        result
    }

    fn next_id(&self) -> Result<String> {
        let id = self
            .sequence
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| anyhow::anyhow!("workload sequence exhausted"))?;
        Ok(format!("request-{id}"))
    }

    async fn start_pair(&self, id: &str, binding: &PreparedComponentBinding) -> Result<()> {
        let status = self
            .host
            .workload_start(WorkloadStartRequest {
                workload_id: id.to_owned(),
                workload: Workload {
                    namespace: "acloud-components".into(),
                    name: id.to_owned(),
                    owner: None,
                    annotations: Default::default(),
                    service: None,
                    plugin_secrets: vec![],
                    volumes: vec![],
                    host_interfaces: vec![WitInterface::from("wasi:http/incoming-handler")],
                    components: vec![
                        part("provider", binding.provider.clone()),
                        part("consumer", binding.consumer.clone()),
                    ],
                },
            })
            .await?
            .workload_status;
        ensure!(
            status.workload_state == WorkloadState::Running,
            "component workload refused: {}",
            status.message
        );
        ensure!(
            self.trigger
                .targets
                .lock()
                .map_err(|_| anyhow::anyhow!("target lock poisoned"))?
                .contains_key(id),
            "component workload has no internal entrypoint"
        );
        Ok(())
    }

    async fn cleanup(&self, id: &str) -> Result<()> {
        self.host
            .workload_stop(WorkloadStopRequest {
                workload_id: id.to_owned(),
            })
            .await
            .context("component workload cleanup failed")?;
        let status = self
            .host
            .workload_status(WorkloadStatusRequest {
                workload_id: id.to_owned(),
            })
            .await?
            .workload_status;
        ensure!(
            status.workload_state == WorkloadState::NotFound
                && !self
                    .trigger
                    .targets
                    .lock()
                    .map_err(|_| anyhow::anyhow!("target lock poisoned"))?
                    .contains_key(id),
            "component workload cleanup has not completed"
        );
        Ok(())
    }

    async fn request(&self, id: &str, request: ComponentRequest) -> Result<ComponentResponse> {
        let (workload, component) = self
            .trigger
            .targets
            .lock()
            .map_err(|_| anyhow::anyhow!("target lock poisoned"))?
            .get(id)
            .cloned()
            .context("internal entrypoint not bound")?;
        let pre = workload
            .components()
            .read()
            .await
            .get(component.as_str())
            .context("internal entrypoint disappeared")?
            .pre_instantiate_ref()?;
        let mut store = workload.new_store(&component).await?;
        store.set_fuel(GUEST_FUEL)?;
        store.fuel_async_yield_interval(Some(100_000))?;
        let request = http::Request::builder()
            .method(request.method)
            .uri(
                http::Uri::builder()
                    .scheme("http")
                    .authority("internal.invalid")
                    .path_and_query(request.path)
                    .build()?,
            )
            .body(
                Full::new(request.body)
                    .map_err(|never| match never {})
                    .boxed_unsync(),
            )?;
        let (sender, receiver) = tokio::sync::oneshot::channel();
        let request = store
            .data_mut()
            .http()
            .new_incoming_request(Scheme::Http, request)?;
        let out = store.data_mut().http().new_response_outparam(sender)?;
        let proxy = ProxyPre::new(pre)?;
        let guest = async move {
            let instance = proxy.instantiate_async(&mut store).await?;
            instance
                .wasi_http_incoming_handler()
                .call_handle(&mut store, request, out)
                .await?;
            Ok::<_, anyhow::Error>(())
        };
        let collect = async {
            let response = receiver
                .await
                .context("component did not respond")?
                .map_err(|error| anyhow::anyhow!("component response failed: {error:?}"))?;
            let status = response.status();
            let body = Limited::new(response.into_body(), MAX_BODY_BYTES)
                .collect()
                .await
                .map_err(|error| anyhow::anyhow!("bounded component response failed: {error}"))?
                .to_bytes();
            Ok::<_, anyhow::Error>(ComponentResponse { status, body })
        };
        let ((), response) = tokio::try_join!(guest, collect)?;
        Ok(response)
    }
}

fn part(name: &str, bytes: Bytes) -> Component {
    Component {
        name: name.into(),
        bytes,
        local_resources: LocalResources {
            memory_limit_mb: 64,
            ..Default::default()
        },
        max_concurrency: 1,
        max_invocations: 1,
        pool_size: 0,
        ..Default::default()
    }
}

fn inspect(
    engine: &wasmtime::Engine,
    bytes: &Bytes,
    edge: Option<&str>,
) -> Result<wasmtime::component::Component> {
    ensure!(
        bytes.len() <= MAX_COMPONENT_BYTES,
        "component exceeds byte limit"
    );
    for payload in wasmparser::Parser::new(0).parse_all(bytes) {
        ensure!(
            !matches!(
                payload?,
                wasmparser::Payload::StartSection { .. }
                    | wasmparser::Payload::ComponentStartSection { .. }
            ),
            "component initialization code is not allowed"
        );
    }
    let component = wasmtime::component::Component::new(engine, bytes)?;
    for (name, imported) in component.component_type().imports(engine) {
        ensure!(
            imported.implements.is_none() && imported.external_id.is_none(),
            "import aliases are not allowed"
        );
        ensure!(
            Some(name) == edge || allowed_standard_import(name),
            "unsupported component import: {name}"
        );
    }
    Ok(component)
}

fn standard_name(name: &str) -> Option<&str> {
    let (interface, version) = name.split_once('@')?;
    let patch = version.strip_prefix("0.2.")?;
    (!patch.is_empty() && patch.bytes().all(|byte| byte.is_ascii_digit())).then_some(interface)
}

fn allowed_standard_import(name: &str) -> bool {
    matches!(
        standard_name(name),
        Some(
            "wasi:cli/environment"
                | "wasi:cli/exit"
                | "wasi:cli/stdin"
                | "wasi:cli/stdout"
                | "wasi:cli/stderr"
                | "wasi:cli/terminal-input"
                | "wasi:cli/terminal-output"
                | "wasi:cli/terminal-stdin"
                | "wasi:cli/terminal-stdout"
                | "wasi:cli/terminal-stderr"
                | "wasi:clocks/monotonic-clock"
                | "wasi:clocks/wall-clock"
                | "wasi:io/error"
                | "wasi:io/poll"
                | "wasi:io/streams"
                | "wasi:http/types"
                | "wasi:random/random"
                | "wasi:random/insecure"
                | "wasi:random/insecure-seed"
                | "wasi:filesystem/types"
                | "wasi:filesystem/preopens"
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn fixture(name: &str) -> Bytes {
        std::fs::read(std::env::var_os(name).expect("run smoke-execute.sh to set fixture paths"))
            .expect("fixture cannot be read")
            .into()
    }

    fn request() -> ComponentRequest {
        ComponentRequest {
            method: http::Method::GET,
            path: "/lamp".parse().unwrap(),
            body: Bytes::new(),
        }
    }

    #[tokio::test]
    #[ignore = "requires separately built vendor WASI components; run smoke-execute.sh"]
    async fn external_vendor_pair_is_dispatched_only_under_current_authority() -> Result<()> {
        let runtime = RuntimeHost::start().await?;
        let p = fixture("VENDOR_PROVIDER");
        let c = fixture("VENDOR_CONSUMER");
        let wrong = fixture("VENDOR_WRONG_PROVIDER");
        let interface = "vendor:catalog/inventory@2.3.1";
        assert!(
            runtime
                .prepare(p.clone(), c.clone(), "vendor:catalog/inventory@2.3.0")
                .is_err()
        );
        assert!(runtime.prepare(wrong, c.clone(), interface).is_err());
        let pair = runtime.prepare(p, c, interface)?;
        let calls = AtomicUsize::new(0);
        let (_alive, cancelled) = tokio::sync::oneshot::channel();
        let revoked = runtime
            .invoke(
                &pair,
                request(),
                || async {
                    ensure!(
                        calls.fetch_add(1, Ordering::SeqCst) == 0,
                        "approval revoked before dispatch"
                    );
                    Ok(())
                },
                cancelled,
            )
            .await;
        assert!(revoked.err().unwrap().to_string().contains("revoked"));
        assert!(runtime.trigger.targets.lock().unwrap().is_empty());
        let (_alive, cancelled) = tokio::sync::oneshot::channel();
        let start = std::time::Instant::now();
        let response = runtime
            .invoke(&pair, request(), || async { Ok(()) }, cancelled)
            .await?;
        eprintln!(
            "synthetic per-call admission/load/invoke/unbind: {:?}",
            start.elapsed()
        );
        assert_eq!(response.status, http::StatusCode::OK);
        assert_eq!(response.body, "lamp:1599");
        let (drop_caller, cancelled) = tokio::sync::oneshot::channel();
        drop(drop_caller);
        let dropped = runtime
            .invoke(&pair, request(), || async { Ok(()) }, cancelled)
            .await;
        assert!(dropped.err().unwrap().to_string().contains("cancelled"));
        assert!(runtime.trigger.targets.lock().unwrap().is_empty());
        runtime.host.stop().await
    }

    #[test]
    fn standard_imports_do_not_allow_ambient_egress() {
        assert!(allowed_standard_import("wasi:http/types@0.2.12"));
        assert!(!allowed_standard_import(
            "wasi:http/outgoing-handler@0.2.12"
        ));
        assert!(!allowed_standard_import("wasi:sockets/tcp@0.2.12"));
        assert!(!allowed_standard_import("wasi:config/store@0.2.0"));
        assert!(!allowed_standard_import("wasi:io/streams@0.3.0"));
    }
}
