mod certificate;
mod change;
mod host;
mod kept;
mod news;
mod plan;
mod trouble;
mod welcome;

pub(super) use kept::ports_check;

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use acloud_apps::{DEFAULT_COMPONENT_SCOPE, PermanentPart};
use acloud_base::rights::Standing;
use acloud_core::Cloud;
use acloud_core::servers::Duty;
use acloud_platform::Outward;
use acloud_rights::zones::ZoneSnapshot;
use acloud_runtime::{
    Absence, Audience, Error, Guest, PluginId, Service, ServiceLimits, ServiceState,
};
use arc_swap::{ArcSwap, ArcSwapOption};
use futures_util::future::join_all;
use tokio::task::JoinHandle;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use super::failure::Failure;
use super::generations::Serving;
use super::running::Core;
use super::surroundings::{Ports, Settings};
use super::work::contained;
use certificate::Certificate;
use welcome::{Networks, Welcome};

const LOOK: Duration = Duration::from_millis(250);
const RETRY: Duration = Duration::from_secs(30);
const GRACE: Duration = Duration::from_secs(10);

enum Phase {
    Starting,
    Running(Arc<Service>),
    LeftOut(Absence),
    Failed { reason: String, at: Instant },
}

struct Entry {
    serial: u64,
    part: PermanentPart,
    phase: Phase,
    holders: Arc<AtomicUsize>,
    is_changing: bool,
}

struct Reach {
    outward: Arc<Outward>,
}

pub(super) type WhileKept = Box<dyn Send + Sync>;

struct Held {
    core: Weak<Core>,
    _while_kept: WhileKept,
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(core) = self.core.upgrade() {
            core.parts.reach.store(None);
            let _gone = std::mem::take(&mut *core.parts.entries());
        }
    }
}

pub(super) struct Parts {
    reach: ArcSwapOption<Reach>,
    ports: Ports,
    public_url: String,
    fixed_zone: Option<String>,
    certificate: Arc<Certificate>,
    zones: Arc<ArcSwap<ZoneSnapshot>>,
    entries: Mutex<HashMap<String, Entry>>,
    changes: TaskTracker,
    is_unsettled: AtomicBool,
    settled_for: ArcSwap<Duty>,
    serial: AtomicU64,
    keeper: Mutex<Option<JoinHandle<Held>>>,
    stop: CancellationToken,
}

impl Parts {
    pub(super) async fn new(
        cloud: &Cloud,
        settings: &Settings,
    ) -> Result<Self, acloud_base::Error> {
        let zones = cloud.access.current().await?;
        Ok(Self {
            certificate: Arc::new(Certificate::new(settings.ports.certificate.clone())),
            reach: ArcSwapOption::empty(),
            ports: settings.ports.clone(),
            public_url: settings.public_url.clone(),
            fixed_zone: settings.fixed_zone.clone(),
            zones: Arc::new(ArcSwap::from_pointee(zones)),
            entries: Mutex::default(),
            changes: TaskTracker::new(),
            is_unsettled: AtomicBool::new(false),
            settled_for: ArcSwap::default(),
            serial: AtomicU64::new(0),
            keeper: Mutex::default(),
            stop: CancellationToken::new(),
        })
    }

    fn entries(&self) -> MutexGuard<'_, HashMap<String, Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn keep(&self, core: &Arc<Core>, outward: Arc<Outward>, while_kept: WhileKept) {
        let mut keeper = self.keeper.lock().unwrap_or_else(PoisonError::into_inner);
        if keeper.is_none() {
            self.reach.store(Some(Arc::new(Reach { outward })));
            let held = Held {
                core: Arc::downgrade(core),
                _while_kept: while_kept,
            };
            let standing = core.cloud.proof.standing();
            let following = follow(Arc::downgrade(core), standing, self.stop.clone());
            let taking_in = take_in(Arc::downgrade(core), self.stop.clone());
            let hearing = news::pass_on(Arc::downgrade(core), self.stop.clone());
            *keeper = Some(tokio::spawn(async move {
                tokio::join!(following, hearing, taking_in);
                held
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
        let _held = match keeper {
            Some(keeper) => keeper.await.ok(),
            None => None,
        };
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
                Phase::Starting | Phase::LeftOut(_) | Phase::Failed { .. } => None,
            })
            .collect()
    }

    fn open(&self) -> BTreeSet<String> {
        let entries = self.entries();
        let open = entries.iter().filter(|(_, entry)| match &entry.phase {
            Phase::Running(service) => service.state() == ServiceState::Running,
            Phase::Starting | Phase::LeftOut(_) | Phase::Failed { .. } => false,
        });
        open.map(|(plugin, _)| plugin.clone()).collect()
    }

    async fn review(&self, cloud: &Cloud) -> Result<(), acloud_base::Error> {
        let audiences: Vec<(String, Audience)> = self
            .entries()
            .iter()
            .filter_map(|(plugin, entry)| match &entry.phase {
                Phase::Running(service) => Some((plugin, service.audiences())),
                Phase::Starting | Phase::LeftOut(_) | Phase::Failed { .. } => None,
            })
            .flat_map(|(plugin, found)| found.into_iter().map(move |one| (plugin.clone(), one)))
            .collect();
        let networks = Networks {
            zones: self.zones.load_full(),
            fixed_zone: self.fixed_zone.clone(),
        };
        let mut guests = Vec::new();
        for (plugin, audience) in &audiences {
            guests.extend(
                audience
                    .guests()
                    .iter()
                    .map(|guest| (plugin.as_str(), guest)),
            );
        }
        let welcome = Welcome::ask(cloud, networks, &guests).await?;
        for (plugin, audience) in &audiences {
            let refused = |guest: &&Guest| welcome.refuses(plugin, guest);
            for guest in audience.guests().iter().filter(refused) {
                audience.cut(guest);
            }
        }
        Ok(())
    }

    pub(super) fn look_again(&self) {
        self.is_unsettled.store(true, Ordering::Release);
    }

    fn is_settled(&self, duty: &Arc<Duty>) -> bool {
        let is_unsettled = self.is_unsettled.swap(false, Ordering::AcqRel);
        !is_unsettled
            && Arc::ptr_eq(&self.settled_for.load(), duty)
            && !self.entries().values().any(
                |entry| matches!(&entry.phase, Phase::Failed { at, .. } if at.elapsed() >= RETRY),
            )
    }
}

async fn close(gone: Vec<Entry>) {
    join_all(gone.iter().filter_map(|entry| match &entry.phase {
        Phase::Running(service) => Some(service.stop()),
        Phase::Starting | Phase::LeftOut(_) | Phase::Failed { .. } => None,
    }))
    .await;
}

async fn take_in(core: Weak<Core>, stop: CancellationToken) {
    let looking = async {
        loop {
            tokio::time::sleep(LOOK).await;
            let Some(core) = core.upgrade() else {
                return;
            };
            core.take_in_newly_ready().await;
        }
    };
    tokio::select! {
        biased;
        () = stop.cancelled() => {}
        () = looking => {}
    }
}

async fn follow(core: Weak<Core>, mut standing: Standing, stop: CancellationToken) {
    loop {
        let is_in_doubt = tokio::select! {
            biased;
            () = stop.cancelled() => return,
            () = standing.until_in_doubt() => true,
            () = tokio::time::sleep(LOOK) => false,
        };
        let Some(core) = core.upgrade() else {
            return;
        };
        core.cloud.servers.has_open(core.parts.open());
        if core.parts.is_settled(&core.cloud.servers.duty()) && !is_in_doubt {
            continue;
        }
        tokio::select! {
            biased;
            () = stop.cancelled() => return,
            () = core.look_after_parts(&mut standing) => {}
        }
    }
}

impl Core {
    async fn look_after_parts(self: &Arc<Self>, standing: &mut Standing) {
        let settled = standing.confirm(|| self.settled_parts()).await;
        if settled.is_none() {
            tracing::error!("connections of plugins are closed: their rights are unknown");
            self.parts.close_all().await;
        }
    }

    async fn settled_parts(self: &Arc<Self>) -> Result<(), String> {
        contained(self.settle_parts())
            .await?
            .map_err(|error| error.to_string())
    }

    async fn settle_parts(self: &Arc<Self>) -> Result<(), acloud_base::Error> {
        let wanted: HashMap<String, PermanentPart> = acloud_apps::permanent_parts(
            &mut *self.cloud.connection().await?,
            DEFAULT_COMPONENT_SCOPE,
        )
        .await?
        .into_iter()
        .map(|part| (part.plugin.clone(), part))
        .collect();
        let zones = self.cloud.access.current().await?;
        self.parts.zones.store(Arc::new(zones));
        let duty = self.cloud.servers.duty();
        self.change_parts(wanted, &duty).await;
        self.parts.settled_for.store(duty);
        self.parts.review(&self.cloud).await
    }

    pub(super) async fn try_new_parts(&self, next: &Serving) -> Result<(), Failure> {
        let current = self.serving_now();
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
                    return Err(Failure::Prepare(Error::Incompatible(reason)));
                }
            }
        }
        Ok(())
    }
}
