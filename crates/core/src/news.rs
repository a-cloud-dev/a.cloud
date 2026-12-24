use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use sqlx::PgPool;
use tokio::sync::{OnceCell, mpsc, watch};

use crate::error::Result;
use crate::events::{EventBus, EventEnvelope};

const CHANNEL: &str = "acloud_news";
const ARRIVING: Duration = Duration::from_millis(20);
const CROWD: usize = 50;
const SPREAD_MILLIS: u64 = 2000;
const SCATTER: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Heard {
    pub news: u64,
    pub checks: u64,
}

type Listeners = Arc<Mutex<HashMap<i64, watch::Sender<Heard>>>>;

#[derive(Debug, PartialEq, Eq)]
enum Signal {
    News(i64),
    Check(i64),
    Missed,
}

fn signal(payload: &str) -> Signal {
    let parsed = payload
        .split_once(':')
        .and_then(|(kind, user)| Some((kind, user.parse().ok()?)));
    match parsed {
        Some(("n", user)) => Signal::News(user),
        Some(("c", user)) => Signal::Check(user),
        _ => Signal::Missed,
    }
}

#[derive(Clone, Debug)]
pub struct News {
    db: PgPool,
    listeners: Listeners,
    listening: Arc<OnceCell<()>>,
}

impl News {
    pub(crate) fn new(db: PgPool) -> Self {
        Self {
            db,
            listeners: Listeners::default(),
            listening: Arc::default(),
        }
    }

    pub async fn follow(&self, user: i64) -> Result<watch::Receiver<Heard>> {
        self.listening.get_or_try_init(|| self.listen()).await?;
        let mut listeners = held(&self.listeners);
        listeners.retain(|_, sender| sender.receiver_count() > 0);
        let sender = listeners
            .entry(user)
            .or_insert_with(|| watch::Sender::new(Heard::default()));
        Ok(sender.subscribe())
    }

    async fn listen(&self) -> Result<()> {
        let signals = EventBus::postgres(self.db.clone())
            .subscribe(CHANNEL)
            .await?;
        tokio::spawn(deliver(signals, Arc::clone(&self.listeners)));
        Ok(())
    }
}

fn held(listeners: &Listeners) -> MutexGuard<'_, HashMap<i64, watch::Sender<Heard>>> {
    listeners.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn deliver(mut signals: mpsc::Receiver<EventEnvelope>, listeners: Listeners) {
    while let Some(first) = signals.recv().await {
        tokio::time::sleep(ARRIVING).await;
        let mut arrived = vec![signal(&first.payload)];
        while let Ok(next) = signals.try_recv() {
            arrived.push(signal(&next.payload));
        }
        spread(arrived, &listeners);
    }
}

fn spread(arrived: Vec<Signal>, listeners: &Listeners) {
    let mut people = HashSet::new();
    let mut checked = HashSet::new();
    let mut is_missed = false;
    for signal in arrived {
        match signal {
            Signal::News(user) => drop(people.insert(user)),
            Signal::Check(user) => drop(checked.insert(user)),
            Signal::Missed => is_missed = true,
        }
    }
    if is_missed {
        let everyone: Vec<i64> = held(listeners).keys().copied().collect();
        people.extend(&everyone);
        checked.extend(&everyone);
    }
    for user in checked {
        tell(listeners, user, |heard| heard.checks += 1);
    }
    let is_crowd = people.len() >= CROWD;
    for user in people {
        if !is_crowd {
            tell(listeners, user, |heard| heard.news += 1);
            continue;
        }
        let listeners = Arc::clone(listeners);
        tokio::spawn(async move {
            tokio::time::sleep(pause(user)).await;
            tell(&listeners, user, |heard| heard.news += 1);
        });
    }
}

fn pause(user: i64) -> Duration {
    let mixed = user.unsigned_abs().wrapping_mul(SCATTER) >> 32;
    Duration::from_millis(mixed % SPREAD_MILLIS)
}

fn tell(listeners: &Listeners, user: i64, change: impl FnOnce(&mut Heard)) {
    if let Some(sender) = held(listeners).get(&user) {
        sender.send_modify(change);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listening(users: std::ops::Range<i64>) -> (Listeners, Vec<watch::Receiver<Heard>>) {
        let listeners = Listeners::default();
        let receivers = users
            .map(|user| {
                let sender = watch::Sender::new(Heard::default());
                let receiver = sender.subscribe();
                held(&listeners).insert(user, sender);
                receiver
            })
            .collect();
        (listeners, receivers)
    }

    fn told(receivers: &[watch::Receiver<Heard>]) -> usize {
        receivers
            .iter()
            .filter(|receiver| receiver.borrow().news > 0)
            .count()
    }

    #[tokio::test]
    async fn a_few_people_are_told_at_once_and_a_crowd_over_two_seconds() {
        let (listeners, few) = listening(1..10);
        spread((1..10).map(Signal::News).collect(), &listeners);
        assert_eq!(told(&few), 9);

        let (listeners, crowd) = listening(1..201);
        spread((1..201).map(Signal::News).collect(), &listeners);
        tokio::time::sleep(Duration::from_millis(500)).await;
        let early = told(&crowd);
        tokio::time::sleep(Duration::from_millis(1600)).await;

        assert!((20..100).contains(&early), "{early}");
        assert_eq!(told(&crowd), 200);
    }

    #[test]
    fn a_lost_connection_tells_everyone_to_read_and_to_be_checked() {
        let (listeners, few) = listening(1..3);

        spread(vec![signal("")], &listeners);

        let expected = Heard { news: 1, checks: 1 };
        assert!(few.iter().all(|receiver| *receiver.borrow() == expected));
    }
}
