use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Deserialize;
use tokio::sync::{OnceCell, mpsc, watch};

use crate::error::Result;
use crate::events::{EventBus, EventEnvelope};
use acloud_apps::DEFAULT_COMPONENT_SCOPE;

const CHANNEL: &str = "acloud_news";
const LIVE: &str = "acloud_plugin_live";
const PERSON: &str = "person";
const EDITION: &str = "e:";
const ARRIVING: Duration = Duration::from_millis(20);
const CROWD: usize = 50;
const SPREAD_MILLIS: u64 = 2000;
const SCATTER: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Heard {
    pub news: u64,
    pub checks: u64,
    pub badges: BTreeMap<String, u64>,
    pub gaps: u64,
    pub editions: BTreeMap<String, u64>,
}

type Listeners = Arc<Mutex<HashMap<i64, watch::Sender<Heard>>>>;

#[derive(Debug, PartialEq, Eq)]
enum Signal {
    News(i64),
    Check(i64),
    Badge(i64, String),
    Edition(i64, String),
    Gap,
    Missed,
}

#[derive(Deserialize)]
struct About {
    kind: String,
    id: String,
}

#[derive(Deserialize)]
struct Changed {
    tenant: String,
    plugin: String,
    subject: About,
}

fn badge(user: &str, app: &str) -> Option<Signal> {
    Some(Signal::Badge(user.parse().ok()?, app.to_owned()))
}

fn edition(user: &str, app: &str) -> Option<Signal> {
    Some(Signal::Edition(user.parse().ok()?, app.to_owned()))
}

fn named(payload: &str) -> Option<Signal> {
    if payload.is_empty() {
        return Some(Signal::Gap);
    }
    let changed: Changed = serde_json::from_str(payload).ok()?;
    let is_here = changed.tenant == DEFAULT_COMPONENT_SCOPE && changed.subject.kind == PERSON;
    is_here.then(|| badge(&changed.subject.id, &changed.plugin))?
}

fn signal(payload: &str) -> Signal {
    if let Some((user, app)) = payload
        .strip_prefix("b:")
        .and_then(|rest| rest.split_once(':'))
    {
        return badge(user, app).unwrap_or(Signal::Missed);
    }
    if let Some((user, app)) = payload
        .strip_prefix(EDITION)
        .and_then(|rest| rest.split_once(':'))
    {
        return edition(user, app).unwrap_or(Signal::Missed);
    }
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
    notices: EventBus,
    listeners: Listeners,
    listening: Arc<OnceCell<()>>,
}

impl News {
    pub(crate) fn new(notices: EventBus) -> Self {
        Self {
            notices,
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

    pub async fn tell_edition(&self, user: i64, app: &str) -> Result<()> {
        let payload = format!("{EDITION}{user}:{app}");
        self.notices.publish(CHANNEL, &payload).await
    }

    async fn listen(&self) -> Result<()> {
        let signals = self.notices.subscribe(CHANNEL).await?;
        let changes = self.notices.subscribe(LIVE).await?;
        tokio::spawn(deliver(signals, Arc::clone(&self.listeners)));
        tokio::spawn(deliver_named(changes, Arc::clone(&self.listeners)));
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

async fn deliver_named(mut changes: mpsc::Receiver<EventEnvelope>, listeners: Listeners) {
    while let Some(change) = changes.recv().await {
        if let Some(signal) = named(&change.payload) {
            spread(vec![signal], &listeners);
        }
    }
}

fn spread(arrived: Vec<Signal>, listeners: &Listeners) {
    let mut people = HashSet::new();
    let mut checked = HashSet::new();
    let mut is_missed = false;
    let mut is_gap = false;
    for signal in arrived {
        match signal {
            Signal::News(user) => drop(people.insert(user)),
            Signal::Check(user) => drop(checked.insert(user)),
            Signal::Badge(user, app) => tell(listeners, user, |heard| {
                *heard.badges.entry(app).or_default() += 1;
            }),
            Signal::Edition(user, app) => tell(listeners, user, |heard| {
                *heard.editions.entry(app).or_default() += 1;
            }),
            Signal::Gap => is_gap = true,
            Signal::Missed => is_missed = true,
        }
    }
    if is_missed || is_gap {
        let everyone: Vec<i64> = held(listeners).keys().copied().collect();
        for user in &everyone {
            tell(listeners, *user, |heard| heard.gaps += 1);
        }
        if is_missed {
            people.extend(&everyone);
            checked.extend(&everyone);
        }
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

    #[tokio::test(start_paused = true)]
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

        let expected = Heard {
            news: 1,
            checks: 1,
            gaps: 1,
            ..Heard::default()
        };
        assert!(few.iter().all(|receiver| *receiver.borrow() == expected));
    }

    fn live(tenant: &str, kind: &str, id: &str) -> String {
        let subject = format!(r#"{{"kind":"{kind}","id":"{id}"}}"#);
        format!(r#"{{"tenant":"{tenant}","plugin":"chat","subject":{subject}}}"#)
    }

    #[test]
    fn only_a_change_about_a_person_of_this_cloud_names_someone() {
        let named_person = named(&live(DEFAULT_COMPONENT_SCOPE, "person", "7"));

        assert_eq!(named_person, Some(Signal::Badge(7, "chat".to_owned())));
        assert_eq!(named(&live(DEFAULT_COMPONENT_SCOPE, "channel", "7")), None);
        assert_eq!(named(&live("elsewhere", "person", "7")), None);
    }

    #[test]
    fn missed_changes_of_an_app_ask_only_for_the_numbers_again() {
        let (listeners, few) = listening(1..3);

        spread(named("").into_iter().collect(), &listeners);

        let expected = Heard {
            gaps: 1,
            ..Heard::default()
        };
        assert!(few.iter().all(|receiver| *receiver.borrow() == expected));
    }

    #[test]
    fn a_notice_tells_only_the_person_it_names() {
        let (listeners, few) = listening(1..4);

        spread(vec![signal("b:2:chat"), signal("b:2:chat")], &listeners);

        let counted: Vec<_> = few.iter().map(|one| one.borrow().badges.clone()).collect();
        assert_eq!(counted[1], BTreeMap::from([("chat".to_owned(), 2)]));
        assert!(counted[0].is_empty() && counted[2].is_empty());
    }

    #[test]
    fn a_new_edition_tells_only_the_person_it_names() {
        let (listeners, few) = listening(1..3);

        spread(vec![signal("e:2:notes")], &listeners);

        let editions = BTreeMap::from([("notes".to_owned(), 1)]);
        assert_eq!(*few[0].borrow(), Heard::default());
        assert_eq!(few[1].borrow().editions, editions);
    }
}
