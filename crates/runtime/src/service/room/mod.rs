mod news;
mod outgoing;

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
    ServiceLoad, StepRunner,
    event::{Arrival, Chunk, Ending, Event, Outcome},
    limits::ServiceLimits,
};

const EVENTS_PER_WAIT: usize = 64;
const ORDERS_PER_LINE: usize = 1_024;
const SHORTEST_WAIT: Duration = Duration::from_millis(10);

struct Line {
    orders: mpsc::Sender<Order>,
    cut: CancellationToken,
    peer: IpAddr,
    is_identified: bool,
    has_arrived: bool,
    is_switching: bool,
    waiting_out: usize,
    news: usize,
    has_missed: bool,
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
    is_draining: bool,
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
    steps: Arc<dyn StepRunner>,
}

fn network(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(v6) => {
            let mut parts = v6.segments();
            parts[4..].fill(0);
            IpAddr::from(parts)
        }
        v4 => v4,
    }
}

impl Room {
    pub(super) fn new(limits: ServiceLimits, steps: Arc<dyn StepRunner>) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                busy_since: Some(Instant::now()),
                ..State::default()
            }),
            wake: Notify::new(),
            ready: watch::Sender::new(false),
            in_bytes: Arc::new(Semaphore::new(limits.part_in_bytes())),
            running_steps: Arc::new(Semaphore::new(limits.max_steps_running)),
            steps,
            limits,
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn seat(&self, peer: IpAddr) -> Option<Seat> {
        let peer = network(peer);
        let mut state = self.state();
        let strangers = || {
            state
                .lines
                .values()
                .filter(|line| !line.is_identified && line.peer == peer)
                .count()
        };
        if state.is_closed
            || state.is_draining
            || state.lines.len() >= self.limits.max_connections
            || strangers() >= self.limits.max_unidentified_per_address
        {
            return None;
        }
        state.last += 1;
        let line = state.last;
        let (sender, orders) = mpsc::channel(ORDERS_PER_LINE);
        let cut = CancellationToken::new();
        state.lines.insert(
            line,
            Line {
                orders: sender,
                cut: cut.clone(),
                peer,
                is_identified: false,
                has_arrived: false,
                is_switching: false,
                waiting_out: 0,
                news: 0,
                has_missed: false,
                names: BTreeSet::new(),
            },
        );
        Some(Seat { line, orders, cut })
    }

    pub(super) fn arrived(&self, line: u64, port: &str, peer: IpAddr) {
        if let Some(found) = self.state().lines.get_mut(&line) {
            found.has_arrived = true;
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
            found.is_identified = true;
        }
    }

    pub(crate) fn step(self: &Arc<Self>, name: String, input: Vec<u8>) -> u64 {
        let bytes = input.len();
        let (step, refusal) = self.state().begin_step(bytes, &self.limits);
        if let Some(refusal) = refusal {
            let answer = Err(refusal.to_owned());
            self.push(Event::Answered(Outcome { step, answer }));
            return step;
        }
        let room = self.clone();
        tokio::spawn(async move {
            let turn = room.running_steps.clone().acquire_owned().await.ok();
            let answer = room.steps.step(&name, input).await;
            let mut state = room.state();
            state.held_bytes = state.held_bytes.saturating_sub(bytes);
            state.events.push_back(Queued {
                event: Event::Answered(Outcome { step, answer }),
                _permit: turn,
            });
            drop(state);
            room.wake.notify_one();
        });
        step
    }

    pub(super) fn drain(&self) -> Vec<u64> {
        let mut state = self.state();
        state.is_draining = true;
        let mut lines: Vec<u64> = state.lines.keys().copied().collect();
        lines.sort_unstable();
        drop(state);
        self.push(Event::Stopping);
        lines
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
    fn begin_switch(&mut self, line: u64) {
        if let Some(found) = self.lines.get_mut(&line) {
            found.is_switching = true;
        }
        self.events.retain(|queued| !queued.event.is_data_of(line));
    }

    fn begin_step(&mut self, bytes: usize, limits: &ServiceLimits) -> (u64, Option<&'static str>) {
        let held = self.held_bytes.saturating_add(bytes);
        let is_full = self.steps >= limits.max_steps_waiting || held > limits.max_part_held_bytes;
        let refusal = if self.is_draining {
            Some("this part is ending")
        } else if is_full {
            Some("too many steps are waiting")
        } else {
            self.held_bytes = held;
            None
        };
        self.last += 1;
        self.steps += 1;
        (self.last, refusal)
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
            Event::Answered(_) => self.steps = self.steps.saturating_sub(1),
            _ => {}
        }
    }
}
