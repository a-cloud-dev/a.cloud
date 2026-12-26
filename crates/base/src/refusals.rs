use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use tokio::time::{MissedTickBehavior, interval_at, timeout};

use crate::audit::{Event, Outcome, append};
use crate::{Actor, Db, Result};

mod folding;

use folding::{Folding, Taken};

const DENIED: &str = "iam.decision.deny";
const OVERFLOW: &str = "audit.overflow";
const WRITTEN_BY: &str = "a.cloud";
const QUEUED: usize = 1024;
const FOLDED_FOR: Duration = Duration::from_secs(60);
const DRAINED_WITHIN: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Refusal {
    pub actor: Actor,
    pub action: String,
    pub kind: &'static str,
    pub object: i64,
    pub rule: Option<i64>,
    pub reason: String,
}

impl Refusal {
    fn event(&self, times: u64) -> Event {
        let mut details = BTreeMap::from([
            ("action".to_owned(), self.action.clone()),
            ("reason".to_owned(), self.reason.clone()),
        ]);
        if let Some(rule) = self.rule {
            details.insert("rule".to_owned(), rule.to_string());
        }
        if times > 1 {
            details.insert("times".to_owned(), times.to_string());
        }
        let event = Event::new(self.actor.account(), DENIED, Outcome::Fail)
            .about(self.kind, &self.object.to_string(), "")
            .with(details);
        match self.actor {
            Actor::Link(id) => Event {
                actor_name: format!("visitor of link {id}"),
                ..event
            },
            Actor::Person(_) | Actor::Agent { .. } => event,
        }
    }
}

fn overflow(missed: u64) -> Event {
    let event =
        Event::new(None, OVERFLOW, Outcome::Fail).about("refusals", "", &missed.to_string());
    Event {
        actor_name: WRITTEN_BY.to_owned(),
        ..event
    }
}

enum Message {
    Refused(Refusal),
    Drain(oneshot::Sender<()>),
}

#[derive(Clone)]
pub struct Refusals {
    db: Db,
    queue: Arc<OnceLock<mpsc::Sender<Message>>>,
    missed: Arc<AtomicU64>,
}

impl Refusals {
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self {
            db,
            queue: Arc::default(),
            missed: Arc::default(),
        }
    }

    pub fn note(&self, refusal: Refusal) {
        let queue = self.queue.get_or_init(|| self.start());
        if queue.try_send(Message::Refused(refusal)).is_err() {
            self.missed.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[must_use]
    pub fn missed(&self) -> u64 {
        self.missed.load(Ordering::Relaxed)
    }

    pub async fn drain(&self) {
        let Some(queue) = self.queue.get() else {
            return;
        };
        let (done, written) = oneshot::channel();
        let drained =
            async { queue.send(Message::Drain(done)).await.is_ok() && written.await.is_ok() };
        if timeout(DRAINED_WITHIN, drained).await != Ok(true) {
            tracing::error!("refusals were not all written to the audit trail");
        }
    }

    fn start(&self) -> mpsc::Sender<Message> {
        let (queue, messages) = mpsc::channel(QUEUED);
        let writer = Writer {
            db: self.db.clone(),
            missed: Arc::clone(&self.missed),
            reported: 0,
            folding: Folding::default(),
        };
        tokio::spawn(writer.run(messages));
        queue
    }
}

struct Writer {
    db: Db,
    missed: Arc<AtomicU64>,
    reported: u64,
    folding: Folding,
}

impl Writer {
    async fn run(mut self, mut messages: mpsc::Receiver<Message>) {
        let mut minute = interval_at(tokio::time::Instant::now() + FOLDED_FOR, FOLDED_FOR);
        minute.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                message = messages.recv() => match message {
                    Some(Message::Refused(refusal)) => self.take(refusal).await,
                    Some(Message::Drain(done)) => {
                        self.finish_minute().await;
                        let _ = done.send(());
                    }
                    None => return self.finish_minute().await,
                },
                _ = minute.tick() => self.finish_minute().await,
            }
        }
    }

    async fn take(&mut self, refusal: Refusal) {
        match self.folding.take(&refusal) {
            Taken::First => self.write(&[refusal.event(1)]).await,
            Taken::Folded => {}
            Taken::Full => {
                self.missed.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    async fn finish_minute(&mut self) {
        let again: Vec<Event> = self
            .folding
            .finish()
            .iter()
            .map(|(refusal, times)| refusal.event(*times))
            .collect();
        self.write(&again).await;
        self.report_missed().await;
    }

    async fn report_missed(&mut self) {
        let missed = self.missed.load(Ordering::Relaxed);
        let since = missed.saturating_sub(self.reported);
        if since == 0 {
            return;
        }
        tracing::error!(missed = since, "refusals are missing in the audit trail");
        match self.append(&[overflow(since)]).await {
            Ok(()) => self.reported = missed,
            Err(error) => tracing::error!(%error, "their number is told a minute later"),
        }
    }

    async fn write(&self, events: &[Event]) {
        if events.is_empty() {
            return;
        }
        if let Err(error) = self.append(events).await {
            tracing::error!(%error, "refusals cannot be written to the audit trail");
            let lost = u64::try_from(events.len()).unwrap_or(u64::MAX);
            self.missed.fetch_add(lost, Ordering::Relaxed);
        }
    }

    async fn append(&self, events: &[Event]) -> Result<()> {
        append(&mut *self.db.connection().await?, events).await
    }
}
