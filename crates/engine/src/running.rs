use std::sync::{Arc, Mutex, RwLock, atomic::AtomicU64};

use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_core::Cloud;
use acloud_core::servers::Duty;
use acloud_platform::{Border, Host, LiveFeeds, WorkRest};
use acloud_runtime::{
    Budget, Call, Caller, Limits, Naming, PluginId, ReadyApps, Reply, Runtime, Val,
};
use tokio::task::JoinHandle;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use super::audit::AuditQueue;
use super::authority::CoreAuthority;
use super::failure::Failure;
use super::flight::told;
use super::generations::{Lease, Refusal, Serving};
use super::held_rooms::HeldRooms;
use super::page_wire::{self, PageVisit};
use super::parts::Parts;
use super::platform::Services;
use super::surroundings::{Settings, Surroundings};
use super::wire::{self, HttpReply, HttpRequest};
use crate::answer::PageAnswer;

pub(super) const HANDLER_INTERFACE: &str = "acloud:http/handler@1.0.0";
pub(super) const SERVE_INTERFACE: &str = "acloud:serve/handler@1.0.0";
pub(super) const PAGE_INTERFACE: &str = "acloud:page/handler@1.0.0";
pub(super) const HANDLER_FUNCTION: &str = "handle";
pub(super) const CALL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(25);

type Sent = (Vec<Val>, Vec<String>, Option<Naming>);

pub(super) struct Endpoint {
    pub(super) interface: &'static str,
    pub(super) function: &'static str,
    pub(super) missing: &'static str,
    pub(super) exported: bool,
    pub(super) value_bytes: Option<usize>,
    pub(super) timeout: std::time::Duration,
}

pub(super) struct Core {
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
    pub(super) followed: Mutex<Arc<Duty>>,
    pub(super) around: Arc<dyn Surroundings>,
}

fn limits() -> Limits {
    let defaults = Limits::for_this_server();
    Limits {
        max_concurrent_per_tenant: defaults.max_concurrent_calls,
        max_queued_per_tenant: defaults.max_queued_calls,
        ..defaults
    }
}

impl Core {
    pub(super) async fn start(
        cloud: Cloud,
        host: Host,
        live: LiveFeeds,
        border: Border,
        ready: ReadyApps,
        (settings, around): (Arc<Settings>, Arc<dyn Surroundings>),
    ) -> Result<Self, Failure> {
        let services = Services::start(&cloud, host, border, around.clone())
            .await
            .map_err(Failure::Lifecycle)?;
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
        .map_err(|error| Failure::Lifecycle(error.to_string()))?;
        let parts = Parts::new(&cloud, &settings).await?;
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
            followed: Mutex::default(),
            around,
        })
    }

    pub(super) async fn active_number(&self) -> Result<i64, Failure> {
        acloud_apps::standing(
            &mut *self.cloud.connection().await?,
            DEFAULT_COMPONENT_SCOPE,
        )
        .await?
        .active
        .ok_or(Failure::NoApps)
    }

    pub(super) async fn handle_http(
        &self,
        lease: &Lease,
        plugin: &str,
        caller: Caller,
        request: HttpRequest,
        cancel: CancellationToken,
    ) -> Result<HttpReply, Failure> {
        let endpoint = Endpoint {
            interface: HANDLER_INTERFACE,
            function: HANDLER_FUNCTION,
            missing: "no HTTP endpoint",
            exported: lease.serving.http_plugins.contains(plugin),
            value_bytes: None,
            timeout: CALL_TIMEOUT,
        };
        let mut request = request;
        let block = Vec::from(std::mem::take(&mut request.body));
        let args = vec![wire::request_value(request)];
        let sent = (args, Vec::new(), Some(wire::named as Naming));
        let called = self
            .call_carrying(lease, plugin, endpoint, caller, (sent, Some(block)), cancel)
            .await?;
        let reply = wire::reply(called.results, called.block);
        let mut answered = reply.ok_or(Failure::Malformed)?;
        answered.body = answered.body.lent(called.lent);
        Ok(answered)
    }

    pub(super) async fn handle_page(
        &self,
        lease: &Lease,
        plugin: &str,
        caller: Caller,
        visit: PageVisit,
        cancel: CancellationToken,
    ) -> Result<PageAnswer, Failure> {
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
        let sent = (args, files, None);
        let called = self
            .call(lease, plugin, endpoint, caller, sent, cancel)
            .await?;
        page_wire::answer(called.results).ok_or(Failure::Malformed)
    }

    pub(super) async fn call(
        &self,
        lease: &Lease,
        plugin: &str,
        endpoint: Endpoint,
        caller: Caller,
        sent: Sent,
        cancel: CancellationToken,
    ) -> Result<Reply, Failure> {
        self.reaching(lease, plugin, endpoint, caller, (sent, None), cancel)
            .await
    }

    pub(super) async fn call_carrying(
        &self,
        lease: &Lease,
        plugin: &str,
        endpoint: Endpoint,
        caller: Caller,
        (sent, block): (Sent, Option<Vec<u8>>),
        cancel: CancellationToken,
    ) -> Result<Reply, Failure> {
        self.reaching(lease, plugin, endpoint, caller, (sent, Some(block)), cancel)
            .await
    }

    async fn reaching(
        &self,
        lease: &Lease,
        plugin: &str,
        endpoint: Endpoint,
        caller: Caller,
        ((args, files, naming), carried): (Sent, Option<Option<Vec<u8>>>),
        cancel: CancellationToken,
    ) -> Result<Reply, Failure> {
        if let Some(why) = lease.serving.left_out.get(plugin) {
            let left_out = acloud_runtime::Error::Unavailable(told(why.into()).to_owned());
            return Err(Failure::Call(left_out));
        }
        if !endpoint.exported {
            let target = format!("{}#{}", endpoint.interface, endpoint.function);
            let missing = acloud_runtime::Error::Unavailable(endpoint.missing.to_owned());
            self.audit.failed(&caller, plugin, &target, &missing);
            return Err(Failure::NoEndpoint);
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
            fuel: Limits::default().max_fuel,
            value_bytes: endpoint.value_bytes,
        };
        let called = match carried {
            Some(block) => {
                self.runtime
                    .invoke_carrying(call, block, budget, cancel, naming)
                    .await
            }
            None => {
                self.runtime
                    .invoke_naming(call, budget, cancel, naming)
                    .await
            }
        };
        called.map_err(Failure::Call)
    }

    pub(super) async fn shutdown(self: Arc<Self>) -> Result<(), String> {
        self.parts.end().await;
        self.retiring.close();
        self.retiring.wait().await;
        self.authority.end_lease().await;
        let core = Arc::into_inner(self).ok_or("component core is still in use")?;
        let runtime = Arc::into_inner(core.runtime).ok_or("component runtime is still in use")?;
        runtime
            .shutdown()
            .await
            .map_err(|error| error.to_string())?;
        drop(core.audit);
        core.audit_writer.await.map_err(|error| error.to_string())
    }
}
