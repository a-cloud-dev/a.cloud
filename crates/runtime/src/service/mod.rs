mod carry;
mod dial;
mod door;
mod event;
mod limits;
mod link;
mod outward;
mod paced;
mod part;
mod room;
mod share;
mod shared;
mod sign_in;
mod signing;
mod sniff;
mod supervise;
mod unproven;

use std::{
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use tokio::{net::TcpListener, sync::watch, time::Instant};
use tokio_rustls::rustls::{ClientConfig, ServerConfig};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::{
    error::{Error, Result},
    pool::Loaded,
    state::Core,
};

pub use limits::ServiceLimits;
pub(crate) use link::{CONNECTIONS, link};
pub use link::{PART, STEPS};
pub use outward::{
    Exchange, Failure, Finding, KeyRecord, LookupKind, Records, Route, Target, Trust,
};
use part::{Part, Rooms};
pub use room::Audience;
pub(crate) use room::Room;
pub use share::Pace;
use share::Share;
pub(crate) use shared::Shared;
pub use sign_in::{KeptKey, SignInForm};
pub use supervise::ServiceState;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Person {
    pub id: Arc<str>,
    pub proof: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guest {
    pub connection: u64,
    pub address: IpAddr,
    pub person: Option<Person>,
    pub target: Option<Arc<Target>>,
}

#[async_trait]
pub trait ServiceHost: Send + Sync + 'static {
    async fn step(
        &self,
        name: &str,
        input: Vec<u8>,
        by: Option<&Guest>,
    ) -> std::result::Result<Vec<u8>, String>;

    fn turned_away(&self, _step: &str, _guest: &Guest) {}

    async fn sign_in(&self, name: &str, password: &str, address: IpAddr) -> Option<Person>;

    async fn unwelcome(&self, guests: &[Guest]) -> std::result::Result<Vec<u64>, String>;

    async fn route(&self, target: &Target) -> std::result::Result<Route, Failure>;

    fn trusted(&self) -> std::result::Result<Arc<ClientConfig>, String>;

    async fn kept_key(&self, target: &Target, name: &str) -> std::result::Result<KeptKey, Failure>;

    async fn look_up(
        &self,
        kind: LookupKind,
        name: &str,
    ) -> std::result::Result<Option<Finding>, Failure>;
}

struct NoHost;

#[async_trait]
impl ServiceHost for NoHost {
    async fn step(
        &self,
        _name: &str,
        _input: Vec<u8>,
        _by: Option<&Guest>,
    ) -> std::result::Result<Vec<u8>, String> {
        Err("this part is only being tried".to_owned())
    }

    async fn sign_in(&self, _name: &str, _password: &str, _address: IpAddr) -> Option<Person> {
        None
    }

    async fn unwelcome(&self, guests: &[Guest]) -> std::result::Result<Vec<u64>, String> {
        Ok(guests.iter().map(|guest| guest.connection).collect())
    }

    async fn route(&self, _target: &Target) -> std::result::Result<Route, Failure> {
        Err(Failure::Denied)
    }

    fn trusted(&self) -> std::result::Result<Arc<ClientConfig>, String> {
        Err("this part is only being tried".to_owned())
    }

    async fn kept_key(
        &self,
        _target: &Target,
        _name: &str,
    ) -> std::result::Result<KeptKey, Failure> {
        Err(Failure::Denied)
    }

    async fn look_up(
        &self,
        _kind: LookupKind,
        _name: &str,
    ) -> std::result::Result<Option<Finding>, Failure> {
        Err(Failure::Denied)
    }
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
    pub host: Arc<dyn ServiceHost>,
    pub certificates: Arc<dyn Certificates>,
}

pub struct Replacement {
    pub limits: ServiceLimits,
    pub host: Arc<dyn ServiceHost>,
    pub grace: Duration,
}

pub struct Service {
    core: Arc<Core>,
    share: Arc<Share>,
    addresses: Vec<SocketAddr>,
    parts: Mutex<Vec<Arc<Part>>>,
    doors: watch::Sender<Rooms>,
    opened: TaskTracker,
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
        let share = Share::new(&spec.limits);
        let part = Part::start(core.clone(), loaded, spec.host, spec.limits, share.clone());
        let doors = watch::Sender::new(part.rooms.clone());
        let stop = CancellationToken::new();
        let opened = TaskTracker::new();
        for (listener, port) in listeners {
            let door = door::Door {
                listener,
                port,
                rooms: doors.subscribe(),
                stop: stop.clone(),
            };
            opened.spawn(door.serve());
        }
        Ok(Self {
            core,
            share,
            addresses,
            parts: Mutex::new(vec![part]),
            doors,
            opened,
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

    pub fn troubles(&self) -> Vec<(String, String)> {
        let rooms = self.rooms();
        rooms.last().map_or_else(Vec::new, |room| room.troubles())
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

    pub fn audiences(&self) -> Vec<Audience> {
        self.rooms().iter().map(Room::audience).collect()
    }

    pub(crate) async fn replace(&self, loaded: Arc<Loaded>, next: Replacement) -> Result<()> {
        let share = self.share.clone();
        let limit = next.limits.event_time;
        let part = Part::start(self.core.clone(), loaded, next.host, next.limits, share);
        let ready = tokio::select! {
            biased;
            () = self.stop.cancelled() => Err(Error::Cancelled),
            ready = ready_in_time(&part, limit) => ready,
        };
        if let Err(error) = ready {
            part.end().await;
            return Err(error);
        }
        let Some(old) = self.take_over(&part) else {
            part.end().await;
            return Err(Error::Cancelled);
        };
        for part in &old {
            part.leave_bit_by_bit(next.grace).await;
        }
        self.parts()
            .retain(|part| !old.iter().any(|ended| Arc::ptr_eq(ended, part)));
        Ok(())
    }

    fn take_over(&self, part: &Arc<Part>) -> Option<Vec<Arc<Part>>> {
        let mut parts = self.parts();
        if self.stop.is_cancelled() {
            return None;
        }
        let old = parts.clone();
        parts.push(part.clone());
        self.doors.send_replace(part.rooms.clone());
        Some(old)
    }

    pub(crate) async fn begins(
        core: Arc<Core>,
        loaded: Arc<Loaded>,
        limits: ServiceLimits,
    ) -> Result<()> {
        core.room_for_a_part()?;
        let share = Share::new(&limits);
        let limit = limits.event_time;
        let part = Part::start(core, loaded, Arc::new(NoHost), limits, share);
        let begun = ready_in_time(&part, limit).await;
        part.end().await;
        begun.map_err(|error| Error::Incompatible(error.to_string()))
    }

    pub async fn finish(&self, grace: Duration) {
        self.stop.cancel();
        let until = Instant::now() + grace;
        let parts = self.parts().clone();
        for part in &parts {
            let left = until.saturating_duration_since(Instant::now());
            part.leave_at_once(left).await;
        }
        self.stop().await;
    }

    pub async fn stop(&self) {
        self.stop.cancel();
        let parts = std::mem::take(&mut *self.parts());
        for part in parts {
            part.end().await;
        }
        self.opened.close();
        self.opened.wait().await;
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

async fn ready_in_time(part: &Part, event_time: Duration) -> Result<()> {
    let limit = event_time.saturating_mul(2);
    tokio::time::timeout(limit, part.becomes_ready())
        .await
        .unwrap_or(Err(Error::Deadline))
}

async fn open(address: SocketAddr) -> Result<(TcpListener, SocketAddr)> {
    let refused = |error: std::io::Error| Error::Unavailable(format!("{address}: {error}"));
    let listener = TcpListener::bind(address).await.map_err(refused)?;
    let address = listener.local_addr().map_err(refused)?;
    Ok((listener, address))
}
