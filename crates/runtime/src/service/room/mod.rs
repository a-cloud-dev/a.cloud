mod leaving;
mod news;
mod outgoing;
mod outward;
mod people;
mod places;
mod secrets;
mod steps;
mod work;

pub use people::Audience;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    net::IpAddr,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use tokio::{
    sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc, watch},
    time::Instant,
};
use tokio_util::sync::CancellationToken;

pub(crate) use outgoing::Order;
pub(crate) use outgoing::cost;
pub(super) use secrets::Asked;

use super::{
    Person, ServiceHost, ServiceLoad, Target,
    event::{Arrival, Chunk, Ending, Event},
    limits::ServiceLimits,
    share::Share,
    shared::{Counted, PerNetwork, Place, Shared},
};

const EVENTS_PER_WAIT: usize = 64;
const ORDERS_PER_LINE: usize = 1_024;
const BREATH: Duration = Duration::from_millis(20);
const SHORTEST_WAIT: Duration = Duration::from_millis(10);

struct Line {
    orders: mpsc::Sender<Order>,
    cut: CancellationToken,
    address: IpAddr,
    place: Option<Place>,
    person: Option<Person>,
    stranger: Option<Counted>,
    is_introduced: bool,
    target: Option<Arc<Target>>,
    counted: Option<Counted>,
    of_share: Option<OwnedSemaphorePermit>,
    is_worker: bool,
    is_unwelcome: bool,
    is_secure: bool,
    is_signing_in: bool,
    has_arrived: bool,
    is_switching: bool,
    waiting_out: usize,
    news: usize,
    has_missed: bool,
    has_unread_sent: bool,
    names: BTreeSet<String>,
}

struct Queued {
    event: Event,
    _permit: Option<OwnedSemaphorePermit>,
}

#[derive(Default)]
struct State {
    events: VecDeque<Queued>,
    lines: HashMap<u64, Line>,
    listeners: HashMap<String, BTreeSet<u64>>,
    held_bytes: usize,
    steps: usize,
    last: u64,
    busy_since: Option<Instant>,
    sign_ins: usize,
    sign_ins_per_network: Arc<PerNetwork>,
    is_leaving: bool,
    refuses_steps: bool,
    is_closed: bool,
    troubles: BTreeMap<String, String>,
    known: VecDeque<IpAddr>,
}

pub(super) struct Seat {
    pub(super) line: u64,
    pub(super) orders: mpsc::Receiver<Order>,
    pub(super) cut: CancellationToken,
}

pub(crate) struct Room {
    pub(super) limits: ServiceLimits,
    state: Mutex<State>,
    wake: Notify,
    ready: watch::Sender<bool>,
    pub(super) in_bytes: Arc<Semaphore>,
    running_steps: Arc<Semaphore>,
    running_sign_ins: Arc<Semaphore>,
    shared: Arc<Shared>,
    share: Arc<Share>,
    host: Arc<dyn ServiceHost>,
    owed: AtomicU64,
}

impl Room {
    pub(super) fn new(
        limits: ServiceLimits,
        host: Arc<dyn ServiceHost>,
        shared: Arc<Shared>,
        share: Arc<Share>,
    ) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                busy_since: Some(Instant::now()),
                ..State::default()
            }),
            wake: Notify::new(),
            ready: watch::Sender::new(false),
            in_bytes: Arc::new(Semaphore::new(limits.part_in_bytes())),
            running_steps: Arc::new(Semaphore::new(limits.max_steps_running)),
            running_sign_ins: Arc::new(Semaphore::new(limits.max_sign_ins_running)),
            shared,
            share,
            host,
            limits,
            owed: AtomicU64::new(0),
        })
    }

    pub(crate) fn charge(&self, price: u64) -> u64 {
        let owed = self.owed.fetch_add(price, Ordering::Relaxed);
        owed.saturating_add(price)
    }

    pub(crate) fn settle(&self) {
        self.owed.store(0, Ordering::Relaxed);
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn arrived(&self, line: u64, port: &str, peer: IpAddr, is_secure: bool) {
        if let Some(found) = self.state().lines.get_mut(&line) {
            found.has_arrived = true;
            found.is_secure = is_secure;
        }
        self.push(Event::Arrived(Arrival {
            connection: line,
            port: port.to_owned(),
            peer: peer.to_canonical().to_string(),
        }));
    }

    pub(super) fn received(&self, line: u64, bytes: Vec<u8>, room: OwnedSemaphorePermit) {
        let event = Event::Received(Chunk {
            connection: line,
            bytes,
        });
        let mut state = self.state();
        let is_wanted = state
            .lines
            .get(&line)
            .is_some_and(|line| !line.is_switching);
        if is_wanted {
            state.events.push_back(Queued {
                event,
                _permit: Some(room),
            });
            drop(state);
            self.wake.notify_one();
        }
    }

    pub(super) fn secured(&self, line: u64) {
        if let Some(found) = self.state().lines.get_mut(&line) {
            found.is_switching = false;
            found.is_secure = true;
        }
        self.push(Event::Secured(line));
    }

    pub(super) fn left(&self, line: u64, reason: String) {
        let mut state = self.state();
        let Some(gone) = state.lines.remove(&line) else {
            return;
        };
        state.held_bytes = state.held_bytes.saturating_sub(gone.waiting_out);
        for name in &gone.names {
            state.stop_listening(name, line);
        }
        if gone.has_arrived && !state.is_closed {
            state.events.push_back(Queued {
                event: Event::Closed(Ending {
                    connection: line,
                    reason,
                }),
                _permit: None,
            });
        }
        drop(state);
        self.wake.notify_one();
    }

    fn push(&self, event: Event) {
        self.state().events.push_back(Queued {
            event,
            _permit: None,
        });
        self.wake.notify_one();
    }

    pub(crate) async fn wait(&self, longest: Option<Duration>) -> Vec<Event> {
        self.ready.send_replace(true);
        self.state().busy_since = None;
        tokio::task::yield_now().await;
        let until =
            longest.and_then(|longest| Instant::now().checked_add(longest.max(SHORTEST_WAIT)));
        loop {
            let ready = self.take();
            if !ready.is_empty() {
                return ready;
            }
            match until {
                None => self.wake.notified().await,
                Some(until) => {
                    let heard = tokio::time::timeout_at(until, self.wake.notified()).await;
                    if heard.is_err() {
                        self.state().busy_since = Some(Instant::now());
                        return Vec::new();
                    }
                }
            }
        }
    }

    pub(crate) async fn breathe(&self) {
        let has_waited = *self.ready.borrow();
        if has_waited {
            self.state().busy_since = None;
        }
        tokio::time::sleep(BREATH).await;
        if has_waited {
            self.state().busy_since = Some(Instant::now());
        }
    }

    fn take(&self) -> Vec<Event> {
        let mut state = self.state();
        let count = state.events.len().min(EVENTS_PER_WAIT);
        let ready: Vec<Event> = state
            .events
            .drain(..count)
            .map(|queued| queued.event)
            .collect();
        for event in &ready {
            state.delivered(event);
        }
        if !ready.is_empty() {
            state.busy_since = Some(Instant::now());
        }
        if !state.events.is_empty() {
            self.wake.notify_one();
        }
        ready
    }

    pub(crate) fn is_flooded(&self) -> bool {
        self.state().events.len() >= self.limits.max_events_waiting
    }

    pub(super) async fn becomes_ready(&self) {
        let mut ready = self.ready.subscribe();
        let _open = ready.wait_for(|is_ready| *is_ready).await;
    }

    pub(super) fn busy_for(&self) -> Duration {
        self.state()
            .busy_since
            .map_or(Duration::ZERO, |since| since.elapsed())
    }

    pub(super) fn load(&self) -> ServiceLoad {
        let state = self.state();
        let free = self.in_bytes.available_permits();
        ServiceLoad {
            connections: state.lines.values().filter(|line| !line.is_worker).count(),
            waiting_in: self.limits.part_in_bytes().saturating_sub(free),
            waiting_out: state.held_bytes,
        }
    }
}

impl State {
    fn begin_switch(&mut self, line: u64) -> bool {
        let Some(found) = self.lines.get_mut(&line) else {
            return false;
        };
        if found.is_switching || found.is_secure {
            found.cut.cancel();
            return false;
        }
        found.is_switching = true;
        self.events.retain(|queued| !queued.event.is_data_of(line));
        true
    }

    fn delivered(&mut self, event: &Event) {
        match event {
            Event::Told(news) => {
                if let Some(line) = self.lines.get_mut(&news.connection) {
                    line.news = line.news.saturating_sub(1);
                }
            }
            Event::Missed(line) => {
                if let Some(line) = self.lines.get_mut(line) {
                    line.has_missed = false;
                }
            }
            Event::Sent(line) => {
                if let Some(line) = self.lines.get_mut(line) {
                    line.has_unread_sent = false;
                }
            }
            Event::Answered(_) => self.steps = self.steps.saturating_sub(1),
            _ => {}
        }
    }
}
