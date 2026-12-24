mod news;
mod outgoing;
mod outward;
mod people;
mod steps;

use std::{
    collections::{BTreeSet, HashMap, VecDeque},
    net::IpAddr,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use tokio::{
    sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc, watch},
    time::Instant,
};
use tokio_util::sync::CancellationToken;

pub(crate) use outgoing::Order;
pub(crate) use outgoing::cost;

use super::{
    Person, ServiceHost, ServiceLoad, Target,
    event::{Arrival, Chunk, Ending, Event},
    limits::ServiceLimits,
    share::Share,
    shared::{Counted, PerNetwork, Place, Shared},
};

const EVENTS_PER_WAIT: usize = 64;
const ORDERS_PER_LINE: usize = 1_024;
const SHORTEST_WAIT: Duration = Duration::from_millis(10);

struct Line {
    orders: mpsc::Sender<Order>,
    cut: CancellationToken,
    address: IpAddr,
    place: Place,
    person: Option<Person>,
    stranger: Option<Counted>,
    target: Option<Arc<Target>>,
    counted: Option<Counted>,
    of_share: Option<OwnedSemaphorePermit>,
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
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn seat(&self, address: IpAddr) -> Option<Seat> {
        let mut state = self.state();
        if state.is_closed
            || state.is_leaving
            || state.events.len() >= self.limits.max_events_waiting / 2
            || state.lines.len() >= self.limits.max_connections
        {
            return None;
        }
        let place = self.shared.place(address)?;
        let most = self.limits.max_unidentified_per_address;
        let stranger = self.shared.strangers.enter(address, most)?;
        Some(state.take_seat(address, place, Some(stranger)))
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

    pub(crate) fn identified(&self, line: u64) {
        if let Some(found) = self.state().lines.get_mut(&line) {
            found.stranger = None;
        }
    }

    pub(super) async fn stays_unknown(&self, line: u64) {
        tokio::time::sleep(self.limits.introduction).await;
        let is_known = {
            let state = self.state();
            let found = state.lines.get(&line);
            found.is_some_and(|line| line.stranger.is_none())
        };
        if is_known {
            std::future::pending::<()>().await;
        }
    }

    pub(super) fn begin_leaving(&self, takes_steps: bool) -> Vec<u64> {
        let mut state = self.state();
        state.is_leaving = true;
        state.refuses_steps = !takes_steps;
        let visitors = state.lines.iter().filter(|(_, line)| line.target.is_none());
        let mut lines: Vec<u64> = visitors.map(|(id, _)| *id).collect();
        lines.sort_unstable();
        lines
    }

    pub(super) fn ask_to_leave(&self, line: u64) {
        if self.state().lines.contains_key(&line) {
            self.push(Event::Stopping(line));
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.state().lines.is_empty()
    }

    pub(super) fn cut(&self, line: u64) {
        if let Some(found) = self.state().lines.get(&line) {
            found.cut.cancel();
        }
    }

    pub(super) fn end(&self) {
        let mut state = self.state();
        state.is_closed = true;
        state.events.clear();
        for line in state.lines.values() {
            line.cut.cancel();
        }
    }

    pub(super) fn load(&self) -> ServiceLoad {
        let state = self.state();
        let free = self.in_bytes.available_permits();
        ServiceLoad {
            connections: state.lines.len(),
            waiting_in: self.limits.part_in_bytes().saturating_sub(free),
            waiting_out: state.held_bytes,
        }
    }
}

impl State {
    fn take_seat(&mut self, address: IpAddr, place: Place, stranger: Option<Counted>) -> Seat {
        self.last += 1;
        let line = self.last;
        let (sender, orders) = mpsc::channel(ORDERS_PER_LINE);
        let cut = CancellationToken::new();
        self.lines.insert(
            line,
            Line {
                orders: sender,
                cut: cut.clone(),
                address: address.to_canonical(),
                place,
                person: None,
                stranger,
                target: None,
                counted: None,
                of_share: None,
                is_secure: false,
                is_signing_in: false,
                has_arrived: false,
                is_switching: false,
                waiting_out: 0,
                news: 0,
                has_missed: false,
                has_unread_sent: false,
                names: BTreeSet::new(),
            },
        );
        Seat { line, orders, cut }
    }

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
