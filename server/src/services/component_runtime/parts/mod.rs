mod certificate;
mod change;
mod host;
mod news;
mod trouble;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

use acloud_core::Cloud;
use acloud_core::access::ZoneSnapshot;
use acloud_core::plugins::{AllowedPort, DEFAULT_COMPONENT_SCOPE};
use acloud_platform::Outward;
use acloud_runtime::{Error, PluginId, Service, ServiceLimits};
use arc_swap::ArcSwap;
use futures_util::future::join_all;
use laravel::Application;
use tokio::task::JoinHandle;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use super::engine::Engine;
use super::failure::RuntimeFailure;
use super::generations::Serving;
use super::work::contained;
use crate::config::{ClusterConfig, PortsConfig, own_ports};
use certificate::Certificate;

const LOOK: Duration = Duration::from_millis(250);
const ASK: Duration = Duration::from_secs(2);
const TRUSTED: Duration = Duration::from_secs(3);
const RETRY: Duration = Duration::from_secs(30);
const GRACE: Duration = Duration::from_secs(10);

pub(super) type Ports = Vec<AllowedPort>;

enum Phase {
    Starting,
    Running(Arc<Service>),
    Failed { reason: String, at: Instant },
}

struct Entry {
    serial: u64,
    ports: Ports,
    phase: Phase,
    is_changing: bool,
}

pub(super) struct Parts {
    app: OnceLock<Application>,
    outward: OnceLock<Arc<Outward>>,
    settings: PortsConfig,
    own_ports: [u16; 6],
    fixed_zone: Option<String>,
    certificate: Arc<Certificate>,
    zones: Arc<ArcSwap<ZoneSnapshot>>,
    entries: Mutex<HashMap<String, Entry>>,
    changes: TaskTracker,
    is_unsettled: AtomicBool,
    serial: AtomicU64,
    keeper: Mutex<Option<JoinHandle<()>>>,
    stop: CancellationToken,
}

struct Known {
    revision: Option<i64>,
    since: Instant,
}

impl Parts {
    pub(super) async fn new(cloud: &Cloud) -> laravel::Result<Self> {
        let settings = laravel::config().section::<PortsConfig>().clone();
        let zones = cloud.access.current().await?;
        Ok(Self {
            certificate: Arc::new(Certificate::new(&settings)),
            app: OnceLock::new(),
            outward: OnceLock::new(),
            settings,
            own_ports: own_ports(),
            fixed_zone: laravel::config()
                .section::<ClusterConfig>()
                .effective_zone(),
            zones: Arc::new(ArcSwap::from_pointee(zones)),
            entries: Mutex::default(),
            changes: TaskTracker::new(),
            is_unsettled: AtomicBool::new(false),
            serial: AtomicU64::new(0),
            keeper: Mutex::default(),
            stop: CancellationToken::new(),
        })
    }

    fn entries(&self) -> MutexGuard<'_, HashMap<String, Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn keep(&self, engine: &Arc<Engine>, app: &Application, outward: Arc<Outward>) {
        let mut keeper = self.keeper.lock().unwrap_or_else(PoisonError::into_inner);
        if keeper.is_none() {
            self.app.get_or_init(|| app.clone());
            self.outward.get_or_init(|| outward);
            let following = follow(Arc::downgrade(engine), self.stop.clone());
            let hearing = news::pass_on(Arc::downgrade(engine), self.stop.clone());
            *keeper = Some(tokio::spawn(async {
                tokio::join!(following, hearing);
            }));
        }
    }

    pub(super) async fn end(&self) {
        self.stop.cancel();
        let keeper = self
            .keeper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(keeper) = keeper {
            let _ended = keeper.await;
        }
        let running = self.running();
        join_all(running.iter().map(|service| service.finish(GRACE))).await;
        self.close_all().await;
        self.changes.close();
        self.changes.wait().await;
    }

    async fn close_all(&self) {
        let gone: Vec<Entry> = self.entries().drain().map(|(_, entry)| entry).collect();
        close(gone).await;
    }

    fn running(&self) -> Vec<Arc<Service>> {
        self.entries()
            .values()
            .filter_map(|entry| match &entry.phase {
                Phase::Running(service) => Some(service.clone()),
                Phase::Starting | Phase::Failed { .. } => None,
            })
            .collect()
    }

    async fn review(&self) -> Result<(), String> {
        for service in self.running() {
            service.review().await?;
        }
        Ok(())
    }

    fn is_settled(&self) -> bool {
        let is_unsettled = self.is_unsettled.swap(false, Ordering::AcqRel);
        !is_unsettled
            && !self.entries().values().any(
                |entry| matches!(&entry.phase, Phase::Failed { at, .. } if at.elapsed() >= RETRY),
            )
    }
}

async fn close(gone: Vec<Entry>) {
    join_all(gone.iter().filter_map(|entry| match &entry.phase {
        Phase::Running(service) => Some(service.stop()),
        Phase::Starting | Phase::Failed { .. } => None,
    }))
    .await;
}

async fn follow(engine: Weak<Engine>, stop: CancellationToken) {
    let mut known = Known {
        revision: None,
        since: Instant::now(),
    };
    loop {
        let Some(engine) = engine.upgrade() else {
            return;
        };
        tokio::select! {
            biased;
            () = stop.cancelled() => return,
            () = engine.look_after_parts(&mut known) => {}
        }
        drop(engine);
        tokio::select! {
            biased;
            () = stop.cancelled() => return,
            () = tokio::time::sleep(LOOK) => {}
        }
    }
}

impl Engine {
    async fn look_after_parts(self: &Arc<Self>, known: &mut Known) {
        let revision = self.authority.revision();
        let is_known = revision.is_some() && revision == known.revision;
        if self.parts.is_settled() && is_known {
            known.since = Instant::now();
            return;
        }
        let asked = Instant::now();
        let outcome = tokio::time::timeout(ASK, contained(self.settle_parts())).await;
        let error = match outcome {
            Ok(Ok(Ok(()))) => {
                *known = Known {
                    revision,
                    since: asked,
                };
                return;
            }
            Ok(Ok(Err(error)) | Err(error)) => error,
            Err(elapsed) => elapsed.to_string(),
        };
        known.revision = None;
        if known.since.elapsed() >= TRUSTED {
            tracing::error!(%error, "connections of plugins are closed: their rights are unknown");
            self.parts.close_all().await;
        }
    }

    async fn settle_parts(self: &Arc<Self>) -> Result<(), String> {
        let text = |error: acloud_core::Error| error.to_string();
        let plugins = &self.cloud.plugins;
        let found = plugins.allowed_ports(DEFAULT_COMPONENT_SCOPE).await;
        let mut wanted: HashMap<String, Ports> = HashMap::new();
        for port in found.map_err(text)? {
            wanted.entry(port.plugin.clone()).or_default().push(port);
        }
        let zones = self.cloud.access.current().await.map_err(text)?;
        self.parts.zones.store(Arc::new(zones));
        self.change_parts(wanted).await;
        self.parts.review().await
    }

    pub(super) async fn try_new_parts(&self, next: &Serving) -> Result<(), RuntimeFailure> {
        let current = self
            .serving
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for plugin in &next.permanent {
            let is_serving = current
                .as_ref()
                .is_some_and(|serving| serving.digests.get(plugin) == next.digests.get(plugin));
            if is_serving {
                continue;
            }
            let member = PluginId::new(plugin.as_str());
            let tried = self
                .runtime
                .try_service(&next.id, &member, ServiceLimits::default())
                .await;
            match tried {
                Ok(()) => {}
                Err(error @ (Error::Unavailable(_) | Error::Overloaded(_))) => {
                    tracing::warn!(plugin, %error, "a permanent part could not be tried");
                }
                Err(error) => {
                    let reason = format!("the permanent part of {plugin} does not begin: {error}");
                    return Err(RuntimeFailure::Prepare(Error::Incompatible(reason)));
                }
            }
        }
        Ok(())
    }
}
