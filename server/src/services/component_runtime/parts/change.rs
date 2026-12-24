use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use acloud_core::plugins::AllowedPort;
use acloud_runtime::{
    Certificates, PluginId, Replacement, Service, ServiceHost, ServiceLimits, ServicePort,
    ServiceSpec,
};

use super::host::PartHost;
use super::{Entry, GRACE, Parts, Phase, Ports, RETRY, close};
use crate::services::component_runtime::engine::Engine;
use crate::services::component_runtime::generations::Lease;

const ALWAYS: &str = "always";
const NEVER: &str = "none";
const NO_CERTIFICATE: &str =
    "this server has no certificate for connections of apps (PLUGIN_TLS_CERT and PLUGIN_TLS_KEY)";

fn digest(ports: &Ports) -> &str {
    ports.first().map_or("", |port| port.digest.as_str())
}

fn are_same_doors(one: &Ports, other: &Ports) -> bool {
    let is_same = |(one, other): (&AllowedPort, &AllowedPort)| {
        (one.epoch, &one.name, one.port, &one.encryption)
            == (other.epoch, &other.name, other.port, &other.encryption)
    };
    one.len() == other.len() && one.iter().zip(other).all(is_same)
}

enum Change {
    Begin(Next),
    Replace(Next, Arc<Service>),
}

struct Next {
    serial: u64,
    plugin: String,
    ports: Ports,
}

impl Parts {
    fn is_wanted(&self, next: &Next) -> bool {
        let entries = self.entries();
        let entry = entries.get(&next.plugin);
        entry.is_some_and(|entry| entry.serial == next.serial)
    }
}

impl Engine {
    pub(super) async fn change_parts(self: &Arc<Self>, wanted: HashMap<String, Ports>) {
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

    fn planned(&self, mut wanted: HashMap<String, Ports>) -> (Vec<Entry>, Vec<Change>) {
        let mut entries = self.parts.entries();
        let mut gone = Vec::new();
        let mut changes = Vec::new();
        let leaving: Vec<String> = entries
            .iter()
            .filter(|(plugin, entry)| {
                wanted
                    .get(*plugin)
                    .is_none_or(|ports| !are_same_doors(ports, &entry.ports))
            })
            .map(|(plugin, _)| plugin.clone())
            .collect();
        for plugin in leaving {
            gone.extend(entries.remove(&plugin));
        }
        for (plugin, entry) in entries.iter_mut().filter(|(_, entry)| !entry.is_changing) {
            let Some(ports) = wanted.get(plugin) else {
                continue;
            };
            let is_new = digest(ports) != digest(&entry.ports);
            let next = Next {
                serial: entry.serial,
                plugin: plugin.clone(),
                ports: ports.clone(),
            };
            match &entry.phase {
                Phase::Running(service) if is_new => {
                    changes.push(Change::Replace(next, service.clone()));
                }
                Phase::Failed { at, .. } if is_new || at.elapsed() >= RETRY => {
                    changes.push(Change::Begin(next));
                }
                _ => continue,
            }
            entry.is_changing = true;
        }
        wanted.retain(|plugin, _| !entries.contains_key(plugin));
        for (plugin, ports) in wanted {
            let serial = self.parts.serial.fetch_add(1, Ordering::Relaxed);
            let entry = Entry {
                serial,
                ports: ports.clone(),
                phase: Phase::Starting,
                is_changing: true,
            };
            entries.insert(plugin.clone(), entry);
            changes.push(Change::Begin(Next {
                serial,
                plugin,
                ports,
            }));
        }
        (gone, changes)
    }

    async fn begin(self: &Arc<Self>, next: Next) {
        let phase = match self.started(&next).await {
            Ok(service) => Phase::Running(Arc::new(service)),
            Err(reason) => {
                tracing::error!(
                    plugin = next.plugin,
                    reason,
                    "a permanent part cannot start"
                );
                Phase::Failed {
                    reason,
                    at: Instant::now(),
                }
            }
        };
        self.changed(next, phase).await;
    }

    async fn replace(self: &Arc<Self>, next: Next, service: Arc<Service>) {
        match self.replaced(&next, &service).await {
            Ok(()) => self.changed(next, Phase::Running(service)).await,
            Err(reason) => {
                tracing::error!(plugin = next.plugin, reason, "a permanent part starts anew");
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
            Phase::Starting | Phase::Failed { .. } => None,
        };
        let left = {
            let mut entries = self.parts.entries();
            match entries.get_mut(&next.plugin) {
                Some(entry) if entry.serial == next.serial => {
                    entry.ports = next.ports;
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
        self.parts.is_unsettled.store(true, Ordering::Release);
    }

    async fn started(self: &Arc<Self>, next: &Next) -> Result<Service, String> {
        let is_encrypted = next.ports.iter().any(|port| port.encryption != NEVER);
        if is_encrypted && self.parts.certificate.current().is_none() {
            return Err(NO_CERTIFICATE.to_owned());
        }
        for port in &next.ports {
            if u16::try_from(port.port).is_ok_and(|port| self.parts.own_ports.contains(&port)) {
                return Err(format!("port {} is already used by a.cloud", port.port));
            }
        }
        let host = &self.parts.settings.host;
        let address: IpAddr = host
            .parse()
            .map_err(|_| format!("PLUGIN_PORTS_HOST is not an address: {host}"))?;
        let lease = self.lease_of(next).await?;
        let spec = ServiceSpec {
            ports: next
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
            .map_err(|error| error.to_string())
    }

    async fn replaced(self: &Arc<Self>, next: &Next, service: &Service) -> Result<(), String> {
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
            .map_err(|error| error.to_string())
    }

    async fn lease_of(&self, next: &Next) -> Result<Lease, String> {
        let lease = self
            .current_lease()
            .await
            .map_err(|error| error.to_string())?;
        let active = lease.serving.digests.get(&next.plugin);
        if active.is_some_and(|active| active == digest(&next.ports)) {
            Ok(lease)
        } else {
            Err("another version is active".to_owned())
        }
    }

    fn part_host(self: &Arc<Self>, next: &Next) -> Arc<dyn ServiceHost> {
        Arc::new(PartHost {
            engine: Arc::downgrade(self),
            cloud: self.cloud.clone(),
            zones: self.parts.zones.clone(),
            fixed_zone: self.parts.fixed_zone.clone(),
            app: self.parts.app.get().cloned(),
            outward: self.parts.outward.get().cloned(),
            plugin: next.plugin.clone(),
            digest: digest(&next.ports).to_owned(),
        })
    }
}
