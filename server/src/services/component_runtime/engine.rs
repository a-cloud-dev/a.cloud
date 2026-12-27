use std::sync::{Arc, Mutex, RwLock, atomic::AtomicU64};

use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_core::Cloud;
use acloud_platform::{Border, LiveFeeds, WorkRest};
use acloud_runtime::{Budget, Call, Caller, Limits, PluginId, ReadyApps, Runtime, Val};
use tokio::task::JoinHandle;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use super::audit::AuditQueue;
use super::authority::CoreAuthority;
use super::failure::RuntimeFailure;
use super::generations::{Lease, Refusal, Serving};
use super::held_rooms::HeldRooms;
use super::page_wire::{self, PageVisit};
use super::parts::Parts;
use super::platform::Services;
use super::wire::{self, HttpReply, HttpRequest};
use crate::support::plugin_page::PageAnswer;

pub(super) const HANDLER_INTERFACE: &str = "acloud:http/handler@1.0.0";
pub(super) const SERVE_INTERFACE: &str = "acloud:serve/handler@1.0.0";
pub(super) const PAGE_INTERFACE: &str = "acloud:page/handler@1.0.0";
pub(super) const HANDLER_FUNCTION: &str = "handle";
pub(super) const CALL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(25);

pub(super) struct Endpoint {
    pub(super) interface: &'static str,
    pub(super) function: &'static str,
    pub(super) missing: &'static str,
    pub(super) exported: bool,
    pub(super) value_bytes: Option<usize>,
    pub(super) timeout: std::time::Duration,
}

pub(super) struct Engine {
    pub(super) runtime: Arc<Runtime>,
    pub(super) cloud: Cloud,
    pub(super) live: LiveFeeds,
    pub(super) services: Services,
    pub(super) authority: Arc<CoreAuthority>,
    pub(super) audit: Arc<AuditQueue>,
    audit_writer: JoinHandle<()>,
    pub(super) serving: RwLock<Option<Arc<Serving>>>,
    pub(super) loading: tokio::sync::Mutex<()>,
    pub(super) switching: tokio::sync::Mutex<()>,
    pub(super) refusal: Mutex<Option<Refusal>>,
    pub(super) sequence: AtomicU64,
    pub(super) retiring: TaskTracker,
    pub(super) parts: Parts,
    pub(super) held_rooms: HeldRooms,
    pub(super) running: tokio::sync::Mutex<std::collections::BTreeMap<String, i64>>,
    pub(super) rest: Arc<WorkRest>,
}

pub(super) fn limits() -> Limits {
    let defaults = Limits::default();
    Limits {
        max_concurrent_per_tenant: defaults.max_concurrent_calls,
        max_queued_per_tenant: defaults.max_queued_calls,
        ..defaults
    }
}

impl Engine {
    pub(super) async fn start(
        cloud: Cloud,
        live: LiveFeeds,
        border: Border,
        ready: ReadyApps,
    ) -> laravel::Result<Self> {
        let services = Services::start(&cloud, border)
            .await
            .map_err(laravel::Error::msg)?;
        let authority = Arc::new(CoreAuthority::new(cloud.clone()));
        let (audit, audit_writer) = AuditQueue::start(cloud.clone());
        let platform = services.platform.clone();
        let runtime = Runtime::start_with_ready_apps(
            limits(),
            authority.clone(),
            audit.clone(),
            platform,
            ready,
        )
        .await
        .map_err(|error| laravel::Error::new(500, error))?;
        let parts = Parts::new(&cloud).await?;
        let held_rooms = HeldRooms::new(&services.capabilities.resources, &cloud, &live.rooms);
        Ok(Self {
            runtime: Arc::new(runtime),
            cloud,
            live,
            services,
            authority,
            audit,
            audit_writer,
            serving: RwLock::default(),
            loading: tokio::sync::Mutex::default(),
            switching: tokio::sync::Mutex::default(),
            refusal: Mutex::default(),
            sequence: AtomicU64::default(),
            retiring: TaskTracker::new(),
            parts,
            held_rooms,
            running: tokio::sync::Mutex::default(),
            rest: Arc::default(),
        })
    }

    pub(super) async fn active_number(&self) -> Result<i64, RuntimeFailure> {
        acloud_apps::standing(
            &mut *self.cloud.connection().await?,
            DEFAULT_COMPONENT_SCOPE,
        )
        .await?
        .active
        .ok_or(RuntimeFailure::NoApps)
    }

    pub(super) async fn handle_http(
        &self,
        lease: &Lease,
        plugin: &str,
        caller: Caller,
        request: HttpRequest,
        cancel: CancellationToken,
    ) -> Result<HttpReply, RuntimeFailure> {
        let endpoint = Endpoint {
            interface: HANDLER_INTERFACE,
            function: HANDLER_FUNCTION,
            missing: "no HTTP endpoint",
            exported: lease.serving.http_plugins.contains(plugin),
            value_bytes: None,
            timeout: CALL_TIMEOUT,
        };
        let args = vec![wire::request_value(request)];
        let results = self
            .call(lease, plugin, endpoint, caller, (args, Vec::new()), cancel)
            .await?;
        wire::reply(results).ok_or(RuntimeFailure::Malformed)
    }

    pub(super) async fn handle_page(
        &self,
        lease: &Lease,
        plugin: &str,
        caller: Caller,
        visit: PageVisit,
        cancel: CancellationToken,
    ) -> Result<PageAnswer, RuntimeFailure> {
        let endpoint = Endpoint {
            interface: PAGE_INTERFACE,
            function: HANDLER_FUNCTION,
            missing: "no page",
            exported: lease.serving.page_plugins.contains(plugin),
            value_bytes: None,
            timeout: CALL_TIMEOUT,
        };
        let files = visit.files.iter().map(|file| file.id.clone()).collect();
        let args = vec![page_wire::visit_value(visit)];
        let results = self
            .call(lease, plugin, endpoint, caller, (args, files), cancel)
            .await?;
        page_wire::answer(results).ok_or(RuntimeFailure::Malformed)
    }

    pub(super) async fn call(
        &self,
        lease: &Lease,
        plugin: &str,
        endpoint: Endpoint,
        caller: Caller,
        (args, files): (Vec<Val>, Vec<String>),
        cancel: CancellationToken,
    ) -> Result<Vec<Val>, RuntimeFailure> {
        if lease.serving.left_out.contains(plugin) {
            let reason = if lease.serving.preparing.contains_key(plugin) {
                "is still being prepared"
            } else {
                "needs an update"
            };
            let left_out = acloud_runtime::Error::Unavailable(reason.to_owned());
            return Err(RuntimeFailure::Call(left_out));
        }
        if !endpoint.exported {
            let target = format!("{}#{}", endpoint.interface, endpoint.function);
            let missing = acloud_runtime::Error::Unavailable(endpoint.missing.to_owned());
            self.audit.failed(&caller, plugin, &target, &missing);
            return Err(RuntimeFailure::NoEndpoint);
        }
        let call = Call {
            generation: lease.serving.id.clone(),
            plugin: PluginId::new(plugin),
            interface: endpoint.interface.to_owned(),
            function: endpoint.function.to_owned(),
            args,
            caller,
            files,
        };
        let budget = Budget {
            timeout: endpoint.timeout,
            fuel: limits().max_fuel,
            value_bytes: endpoint.value_bytes,
        };
        let reply = self
            .runtime
            .invoke(call, budget, cancel)
            .await
            .map_err(RuntimeFailure::Call)?;
        Ok(reply.results)
    }

    pub(super) async fn shutdown(self: Arc<Self>) -> Result<(), String> {
        self.parts.end().await;
        self.retiring.close();
        self.retiring.wait().await;
        let engine = Arc::into_inner(self).ok_or("component engine is still in use")?;
        let runtime = Arc::into_inner(engine.runtime).ok_or("component runtime is still in use")?;
        runtime
            .shutdown()
            .await
            .map_err(|error| error.to_string())?;
        drop(engine.audit);
        engine.audit_writer.await.map_err(|error| error.to_string())
    }
}
