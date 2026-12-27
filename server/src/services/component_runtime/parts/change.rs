use std::collections::HashMap;
use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use acloud_apps::PermanentPart;
use acloud_runtime::{
    Absence, Certificates, PluginId, Replacement, Service, ServiceHost, ServiceLimits, ServicePort,
    ServiceSpec,
};

use super::host::PartHost;
use super::{Entry, GRACE, Parts, Phase, RETRY, close};
use crate::services::component_runtime::engine::Engine;
use crate::services::component_runtime::flight::told;
use crate::services::component_runtime::generations::Lease;

const ALWAYS: &str = "always";
const NEVER: &str = "none";
const NO_CERTIFICATE: &str =
    "this server has no certificate for connections of apps (PLUGIN_TLS_CERT and PLUGIN_TLS_KEY)";

fn are_same_doors(one: &PermanentPart, other: &PermanentPart) -> bool {
    one.epoch == other.epoch && one.ports == other.ports
}

enum Change {
    Begin(Next),
    Replace(Next, Arc<Service>),
}

struct Next {
    serial: u64,
    plugin: String,
    part: PermanentPart,
}

enum Hindrance {
    LeftOut(Absence),
    Failure(String),
}

impl From<String> for Hindrance {
    fn from(reason: String) -> Self {
        Self::Failure(reason)
    }
}

impl From<Hindrance> for Phase {
    fn from(hindrance: Hindrance) -> Self {
        match hindrance {
            Hindrance::LeftOut(why) => Self::LeftOut(why),
            Hindrance::Failure(reason) => Self::Failed {
                reason,
                at: Instant::now(),
            },
        }
    }
}

impl Phase {
    fn may_begin(&self, left_out: Option<&Absence>) -> bool {
        match self {
            Self::Starting | Self::Running(_) => false,
            Self::LeftOut(why) => left_out != Some(why),
            Self::Failed { at, .. } => at.elapsed() >= RETRY,
        }
    }
}

impl fmt::Display for Hindrance {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LeftOut(why) => write!(to, "this app {}", told(*why)),
            Self::Failure(reason) => to.write_str(reason),
        }
    }
}

impl Parts {
    fn is_wanted(&self, next: &Next) -> bool {
        let entries = self.entries();
        let entry = entries.get(&next.plugin);
        entry.is_some_and(|entry| entry.serial == next.serial)
    }
}

impl Engine {
    pub(super) async fn change_parts(self: &Arc<Self>, wanted: HashMap<String, PermanentPart>) {
        let (gone, changes) = self.planned(wanted);
        let engine = self.clone();
        let changing = async move {
            close(gone).await;
            engine.start_changes(changes);
        };
        let done = tokio::spawn(self.parts.changes.track_future(changing)).await;
        if let Err(error) = done {
            tracing::error!(%error, "cannot change the permanent parts");
        }
    }

    fn start_changes(self: &Arc<Self>, changes: Vec<Change>) {
        for change in changes {
            let engine = self.clone();
            let work = async move {
                match change {
                    Change::Begin(next) => engine.begin(next).await,
                    Change::Replace(next, service) => engine.replace(next, service).await,
                }
            };
            tokio::spawn(self.parts.changes.track_future(work));
        }
    }

    fn planned(&self, mut wanted: HashMap<String, PermanentPart>) -> (Vec<Entry>, Vec<Change>) {
        let left_out = self.left_out_now();
        let mut entries = self.parts.entries();
        let mut gone = Vec::new();
        let mut changes = Vec::new();
        let leaving: Vec<String> = entries
            .iter()
            .filter(|(plugin, entry)| {
                wanted
                    .get(*plugin)
                    .is_none_or(|part| !are_same_doors(part, &entry.part))
            })
            .map(|(plugin, _)| plugin.clone())
            .collect();
        for plugin in leaving {
            gone.extend(entries.remove(&plugin));
        }
        for (plugin, entry) in entries.iter_mut().filter(|(_, entry)| !entry.is_changing) {
            let Some(part) = wanted.get(plugin) else {
                continue;
            };
            let is_new = part.digest != entry.part.digest;
            let next = Next {
                serial: entry.serial,
                plugin: plugin.clone(),
                part: part.clone(),
            };
            match &entry.phase {
                Phase::Running(service) if is_new => {
                    changes.push(Change::Replace(next, service.clone()));
                }
                phase if is_new || phase.may_begin(left_out.get(plugin)) => {
                    changes.push(Change::Begin(next));
                }
                _ => continue,
            }
            entry.is_changing = true;
        }
        wanted.retain(|plugin, _| !entries.contains_key(plugin));
        for (plugin, part) in wanted {
            let serial = self.parts.serial.fetch_add(1, Ordering::Relaxed);
            let entry = Entry {
                serial,
                part: part.clone(),
                phase: Phase::Starting,
                is_changing: true,
            };
            entries.insert(plugin.clone(), entry);
            changes.push(Change::Begin(Next {
                serial,
                plugin,
                part,
            }));
        }
        (gone, changes)
    }

    async fn begin(self: &Arc<Self>, next: Next) {
        let phase = match self.started(&next).await {
            Ok(service) => Phase::Running(Arc::new(service)),
            Err(hindrance) => {
                let plugin = &next.plugin;
                match &hindrance {
                    Hindrance::LeftOut(_) => {
                        tracing::warn!(plugin, reason = %hindrance, "a permanent part waits for its app");
                    }
                    Hindrance::Failure(reason) => {
                        tracing::error!(plugin, reason, "a permanent part cannot start");
                    }
                }
                hindrance.into()
            }
        };
        self.changed(next, phase).await;
    }

    async fn replace(self: &Arc<Self>, next: Next, service: Arc<Service>) {
        match self.replaced(&next, &service).await {
            Ok(()) => self.changed(next, Phase::Running(service)).await,
            Err(reason) => {
                tracing::error!(plugin = next.plugin, %reason, "a permanent part starts anew");
                service.stop().await;
                if self.parts.is_wanted(&next) {
                    self.begin(next).await;
                }
            }
        }
    }

    async fn changed(&self, next: Next, phase: Phase) {
        let begun = match &phase {
            Phase::Running(service) => Some(service.clone()),
            Phase::Starting | Phase::LeftOut(_) | Phase::Failed { .. } => None,
        };
        let left = {
            let mut entries = self.parts.entries();
            match entries.get_mut(&next.plugin) {
                Some(entry) if entry.serial == next.serial => {
                    entry.part = next.part;
                    entry.phase = phase;
                    entry.is_changing = false;
                    None
                }
                _ => Some(phase),
            }
        };
        if let Some(service) = begun {
            service.missed();
        }
        if let Some(Phase::Running(service)) = left {
            service.stop().await;
        }
        self.parts.look_again();
    }

    async fn started(self: &Arc<Self>, next: &Next) -> Result<Service, Hindrance> {
        let is_encrypted = next.part.ports.iter().any(|port| port.encryption != NEVER);
        if is_encrypted && self.parts.certificate.current().is_none() {
            return Err(NO_CERTIFICATE.to_owned().into());
        }
        for port in &next.part.ports {
            if self.parts.is_kept(port.port) {
                return Err(format!("port {} is not free for apps", port.port).into());
            }
        }
        let host = &self.parts.settings.host;
        let address: IpAddr = host
            .parse()
            .map_err(|_| format!("PLUGIN_PORTS_HOST is not an address: {host}"))?;
        let lease = self.lease_of(next).await?;
        let spec = ServiceSpec {
            ports: next
                .part
                .ports
                .iter()
                .map(|port| {
                    Ok(ServicePort {
                        name: port.name.clone(),
                        address: SocketAddr::new(address, u16::try_from(port.port)?),
                        is_secure: port.encryption == ALWAYS,
                    })
                })
                .collect::<Result<_, std::num::TryFromIntError>>()
                .map_err(|error| error.to_string())?,
            limits: ServiceLimits::default(),
            host: self.part_host(next),
            certificates: self.parts.certificate.clone(),
        };
        let plugin = PluginId::new(next.plugin.as_str());
        self.runtime
            .start_service(&lease.serving.id, &plugin, spec)
            .await
            .map_err(|error| Hindrance::Failure(error.to_string()))
    }

    async fn replaced(self: &Arc<Self>, next: &Next, service: &Service) -> Result<(), Hindrance> {
        let lease = self.lease_of(next).await?;
        let replacement = Replacement {
            limits: ServiceLimits::default(),
            host: self.part_host(next),
            grace: GRACE,
        };
        let plugin = PluginId::new(next.plugin.as_str());
        self.runtime
            .replace_service(service, &lease.serving.id, &plugin, replacement)
            .await
            .map_err(|error| Hindrance::Failure(error.to_string()))
    }

    async fn lease_of(&self, next: &Next) -> Result<Lease, Hindrance> {
        let lease = self
            .current_lease()
            .await
            .map_err(|error| error.to_string())?;
        if let Some(why) = lease.serving.left_out.get(&next.plugin) {
            return Err(Hindrance::LeftOut(why.into()));
        }
        let active = lease.serving.digests.get(&next.plugin);
        if active.is_some_and(|active| active == &next.part.digest) {
            Ok(lease)
        } else {
            Err("another version is active".to_owned().into())
        }
    }

    fn part_host(self: &Arc<Self>, next: &Next) -> Arc<dyn ServiceHost> {
        let reach = self.parts.reach.load();
        Arc::new(PartHost {
            engine: Arc::downgrade(self),
            cloud: self.cloud.clone(),
            zones: self.parts.zones.clone(),
            fixed_zone: self.parts.fixed_zone.clone(),
            app: reach.as_ref().map(|reach| reach.app.clone()),
            outward: reach.as_ref().map(|reach| reach.outward.clone()),
            plugin: next.plugin.clone(),
            digest: next.part.digest.clone(),
        })
    }
}
