mod carry;
mod door;
mod event;
mod limits;
mod link;
mod part;
mod room;
mod supervise;

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use tokio::{net::TcpListener, sync::watch};
use tokio_rustls::rustls::ServerConfig;
use tokio_util::sync::CancellationToken;

use crate::{
    error::{Error, Result},
    pool::Loaded,
    state::Core,
};

pub use limits::ServiceLimits;
pub(crate) use link::{CONNECTIONS, PART, link};
use part::{Part, Rooms};
pub(crate) use room::Room;
pub use supervise::ServiceState;

#[async_trait]
pub trait StepRunner: Send + Sync + 'static {
    async fn step(&self, name: &str, input: Vec<u8>) -> std::result::Result<Vec<u8>, String>;
}

pub trait Certificates: Send + Sync + 'static {
    fn current(&self) -> Option<Arc<ServerConfig>>;
}

#[derive(Clone, Debug)]
pub struct ServicePort {
    pub name: String,
    pub address: SocketAddr,
    pub is_secure: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ServiceLoad {
    pub connections: usize,
    pub waiting_in: usize,
    pub waiting_out: usize,
}

pub struct ServiceSpec {
    pub ports: Vec<ServicePort>,
    pub limits: ServiceLimits,
    pub steps: Arc<dyn StepRunner>,
    pub certificates: Arc<dyn Certificates>,
}

pub struct Replacement {
    pub limits: ServiceLimits,
    pub steps: Arc<dyn StepRunner>,
    pub grace: Duration,
}

pub struct Service {
    core: Arc<Core>,
    addresses: Vec<SocketAddr>,
    parts: Mutex<Vec<Arc<Part>>>,
    doors: watch::Sender<Rooms>,
    stop: CancellationToken,
}

impl Service {
    pub(crate) async fn start(
        core: Arc<Core>,
        loaded: Arc<Loaded>,
        spec: ServiceSpec,
    ) -> Result<Self> {
        let mut listeners = Vec::new();
        let mut addresses = Vec::new();
        for port in spec.ports {
            let (listener, address) = open(port.address).await?;
            addresses.push(address);
            let carried = carry::Port {
                name: port.name.into(),
                is_secure: port.is_secure,
                certificates: spec.certificates.clone(),
            };
            listeners.push((listener, Arc::new(carried)));
        }
        let part = Part::start(core.clone(), loaded, spec.steps, spec.limits);
        let doors = watch::Sender::new(part.rooms.clone());
        let stop = CancellationToken::new();
        for (listener, port) in listeners {
            let door = door::Door {
                listener,
                port,
                rooms: doors.subscribe(),
                stop: stop.clone(),
            };
            tokio::spawn(door.serve());
        }
        Ok(Self {
            core,
            addresses,
            parts: Mutex::new(vec![part]),
            doors,
            stop,
        })
    }

    pub fn addresses(&self) -> &[SocketAddr] {
        &self.addresses
    }

    pub fn state(&self) -> ServiceState {
        self.parts()
            .last()
            .map_or(ServiceState::Stopped, |part| part.state.borrow().clone())
    }

    pub fn load(&self) -> ServiceLoad {
        self.rooms()
            .iter()
            .map(|room| room.load())
            .fold(ServiceLoad::default(), |sum, room| ServiceLoad {
                connections: sum.connections + room.connections,
                waiting_in: sum.waiting_in + room.waiting_in,
                waiting_out: sum.waiting_out + room.waiting_out,
            })
    }

    pub fn tell(&self, name: &str, text: &str) {
        for room in self.rooms() {
            room.tell(name, text);
        }
    }

    pub fn missed(&self) {
        for room in self.rooms() {
            room.missed();
        }
    }

    pub(crate) async fn replace(&self, loaded: Arc<Loaded>, next: Replacement) -> Result<()> {
        let part = Part::start(self.core.clone(), loaded, next.steps, next.limits);
        part.becomes_ready().await?;
        self.doors.send_replace(part.rooms.clone());
        let old: Vec<Arc<Part>> = self.parts().iter().cloned().collect();
        self.parts().push(part);
        for part in &old {
            part.drain(next.grace).await;
        }
        self.parts()
            .retain(|part| !old.iter().any(|ended| Arc::ptr_eq(ended, part)));
        Ok(())
    }

    pub async fn stop(&self) {
        self.stop.cancel();
        let parts = std::mem::take(&mut *self.parts());
        for part in parts {
            part.end().await;
        }
    }

    fn rooms(&self) -> Vec<Arc<Room>> {
        self.parts().iter().filter_map(|part| part.room()).collect()
    }

    fn parts(&self) -> MutexGuard<'_, Vec<Arc<Part>>> {
        self.parts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

async fn open(address: SocketAddr) -> Result<(TcpListener, SocketAddr)> {
    let refused = |error: std::io::Error| Error::Unavailable(format!("{address}: {error}"));
    let listener = TcpListener::bind(address).await.map_err(refused)?;
    let address = listener.local_addr().map_err(refused)?;
    Ok((listener, address))
}
