mod address;
mod feed;
mod line;
mod pace;
mod rooms;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use acloud_base::secret::random_token;
use acloud_core::identity::SessionKey;
use acloud_platform::{Following, LiveChange, LiveFeeds, now_millis};
use acloud_rights::resources::LiveSubject;
use acloud_runtime::{Caller, Identity};
use axum::Extension;
use axum::http::HeaderMap;
use laravel::http::sse::{Event, EventStream, Sender};
use laravel::prelude::*;
use serde::Serialize;
use tokio::sync::broadcast::error::{RecvError, TryRecvError};
use tokio::sync::mpsc;
use tokio::time::{Instant, interval, sleep, sleep_until, timeout};

pub use self::address::Watching;
pub(super) use self::address::address;

use self::address::About;
use self::feed::Feed;
use self::line::Line;
use self::pace::Pace;
use self::rooms::Rooms;

use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::handlers::plugin_api::caller;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::identity::login::DEVICE_KEY;
use crate::services::component_runtime::{Engine, Unheld, Visitor};
use crate::support::Account;
use crate::support::plugin_page::Watched;

const STREAM_LIFETIME: Duration = Duration::from_secs(300);
const SWEEP: Duration = Duration::from_secs(10);
const STREAM_NAME: usize = 24;
const FAREWELL: Duration = Duration::from_secs(1);
const ON_THE_WAY_MILLIS: i64 = 1_000;

#[derive(Serialize)]
struct Again {
    only: Vec<String>,
}

fn gone() -> Failure {
    Failure::from(laravel::abort(404))
}

async fn until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}

struct Watch {
    plugin: String,
    caller: Caller,
    watched: Vec<Watched>,
    following: Following,
    is_back: bool,
    up_to_date: Arc<AtomicI64>,
}

pub(crate) async fn stream(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, viewer, about)): Params<(String, String, String)>,
    live: Inject<LiveFeeds>,
    runtime: Inject<Engine>,
    session: Session,
    headers: HeaderMap,
) -> Result<EventStream> {
    let caller = caller(&account, &zone);
    if !matches!(&caller.identity, Identity::User(user) if **user == *viewer) {
        return Err(gone());
    }
    let about = About::read(&about).ok_or_else(gone)?;
    let flight = runtime.flight().await.map_err(runtime_failure)?;
    flight
        .may_watch(&plugin, &caller, &[])
        .await
        .map_err(runtime_failure)?;
    let token = session.get::<String>(DEVICE_KEY);
    let visitor = Visitor {
        caller: &caller,
        session: SessionKey::of(&token.ok_or_else(|| Failure::from(laravel::abort(401)))?),
        origin: &zone.origin,
    };
    let (decided, verdicts) = mpsc::unbounded_channel();
    let place = match flight.hold_stream(&plugin, visitor, decided) {
        Ok(place) => place,
        Err(Unheld::NoPerson) => return Err(gone()),
        Err(Unheld::TooMany) => return Ok(only(about.later((&plugin, &viewer), true)?)),
    };
    drop(flight);
    let up_to_date = Arc::new(AtomicI64::new(about.drawn));
    let watch = Watch {
        following: live.changes.follow(about.drawn).await?,
        watched: about.watched.clone(),
        is_back: headers.contains_key("last-event-id"),
        up_to_date: Arc::clone(&up_to_date),
        plugin: plugin.clone(),
        caller,
    };
    let notices = live.rooms.follow().await?;
    let runtime = Engine::clone(&runtime);
    let live = LiveFeeds::clone(&live);
    Ok(EventStream::channel(async move |sender| {
        laravel::task::background(async move {
            let over = place.over.clone();
            let mut rooms = Rooms::new(random_token(STREAM_NAME), place);
            let feed = Feed { notices, verdicts };
            let began = Instant::now();
            tokio::select! {
                biased;
                () = over.cancelled() => {}
                () = watch.run((&live, &runtime), (&mut rooms, feed), &sender) => {}
            }
            if rooms.is_refused() {
                rooms.withdraw(&sender).await;
            } else if over.is_cancelled() || began.elapsed() < STREAM_LIFETIME {
                let drawn = up_to_date.load(Ordering::Relaxed);
                pause(&About { drawn, ..about }, (&plugin, &viewer), &sender).await;
            }
            drop(sender);
            rooms.end(&live.rooms).await;
            Ok(())
        })
    })
    .without_end_event())
}

fn only(event: Event) -> EventStream {
    EventStream::channel(async move |sender| {
        let _ = sender.send(event).await;
        Ok(())
    })
    .without_end_event()
}

async fn pause(about: &About, page: (&str, &str), sender: &Sender) {
    match about.later(page, false) {
        Ok(later) => {
            let _ = timeout(FAREWELL, sender.send(later)).await;
        }
        Err(_) => tracing::warn!("a page is not told when to come back"),
    }
}

impl Watch {
    async fn run(
        mut self,
        (live, runtime): (&LiveFeeds, &Engine),
        (rooms, mut feed): (&mut Rooms, Feed),
        sender: &Sender,
    ) {
        let hello = Event::new("hello", rooms.stream.clone()).id(now_millis().to_string());
        if sender.send(hello).await.is_err() {
            return;
        }
        let first = if self.is_back {
            self.every()
        } else {
            let missed = self.following.missed.as_ref();
            missed.map_or_else(|| self.every(), |missed| self.matching(missed))
        };
        if !first.is_empty() && !self.report(runtime, &first, sender).await {
            return;
        }
        let line = Line {
            plugin: &self.plugin.clone(),
            caller: &self.caller.clone(),
            rooms: &live.rooms,
            runtime,
            sender,
        };
        self.follow(&line, rooms, &mut feed).await;
    }

    async fn follow(&mut self, line: &Line<'_>, rooms: &mut Rooms, feed: &mut Feed) {
        let ends = sleep(STREAM_LIFETIME);
        tokio::pin!(ends);
        let mut sweeps = interval(SWEEP);
        let mut found = BTreeSet::new();
        let mut pace = Pace::default();
        let mut gathered: Option<Instant> = None;
        loop {
            self.note_the_time(&found);
            let goes_on = tokio::select! {
                () = line.sender.closed() => false,
                () = &mut ends => false,
                change = self.following.changes.recv() => {
                    let is_open = self.take(change, &mut found);
                    if !found.is_empty() {
                        gathered = gathered.or_else(|| Some(pace.due(Instant::now())));
                    }
                    is_open
                }
                () = until(gathered) => {
                    self.gather(&mut found);
                    gathered = None;
                    pace.sent(Instant::now());
                    let changed = std::mem::take(&mut found);
                    self.report(line.runtime, &changed, line.sender).await
                }
                heard = feed.next() => rooms.take_in(line, heard).await,
                _ = sweeps.tick() => rooms.sweep(line).await,
            };
            if !goes_on {
                return;
            }
        }
    }

    fn note_the_time(&self, found: &BTreeSet<usize>) {
        if found.is_empty() && self.following.changes.is_empty() {
            let now = now_millis() - ON_THE_WAY_MILLIS;
            self.up_to_date.fetch_max(now, Ordering::Relaxed);
        }
    }

    fn every(&self) -> BTreeSet<usize> {
        (0..self.watched.len()).collect()
    }

    fn take(
        &self,
        change: std::result::Result<Option<Arc<LiveChange>>, RecvError>,
        found: &mut BTreeSet<usize>,
    ) -> bool {
        match change {
            Ok(Some(change)) => found.extend(self.matching(&[change])),
            Ok(None) | Err(RecvError::Lagged(_)) => found.extend(self.every()),
            Err(RecvError::Closed) => return false,
        }
        true
    }

    fn gather(&mut self, found: &mut BTreeSet<usize>) {
        loop {
            match self.following.changes.try_recv() {
                Ok(Some(change)) => found.extend(self.matching(&[change])),
                Ok(None) | Err(TryRecvError::Lagged(_)) => found.extend(self.every()),
                Err(TryRecvError::Empty | TryRecvError::Closed) => return,
            }
        }
    }

    fn matching(&self, changes: &[Arc<LiveChange>]) -> BTreeSet<usize> {
        let is_about = |watched: &Watched, change: &LiveChange| {
            change.tenant == self.caller.tenant.as_str()
                && change.plugin == self.plugin
                && change.subject == watched.about
        };
        (0..self.watched.len())
            .filter(|index| {
                changes
                    .iter()
                    .any(|change| is_about(&self.watched[*index], change))
            })
            .collect()
    }

    async fn report(&self, runtime: &Engine, changed: &BTreeSet<usize>, sender: &Sender) -> bool {
        let subjects: Vec<&LiveSubject> = changed
            .iter()
            .map(|index| &self.watched[*index].about)
            .collect();
        let Ok(flight) = runtime.flight().await else {
            return false;
        };
        let Ok(allowed) = flight
            .may_watch(&self.plugin, &self.caller, &subjects)
            .await
        else {
            return false;
        };
        let watched: Vec<&Watched> = changed
            .iter()
            .zip(allowed)
            .filter(|(_, may)| *may)
            .map(|(index, _)| &self.watched[*index])
            .collect();
        if watched.is_empty() {
            return true;
        }
        let is_everything = watched.iter().any(|watched| watched.only.is_empty());
        let only: BTreeSet<&String> = watched.iter().flat_map(|watched| &watched.only).collect();
        let again = Again {
            only: only
                .into_iter()
                .filter(|_| !is_everything)
                .cloned()
                .collect(),
        };
        sender.send(Event::message(Json(again))).await.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use acloud_runtime::{Scope, TenantId, Zone};
    use tokio::sync::broadcast;

    use super::*;

    fn watched(id: &str) -> Watched {
        Watched {
            about: LiveSubject {
                kind: "list".to_owned(),
                id: id.to_owned(),
            },
            only: Vec::new(),
        }
    }

    fn change(id: &str) -> Option<Arc<LiveChange>> {
        Some(Arc::new(LiveChange {
            tenant: "default".to_owned(),
            plugin: "notes".to_owned(),
            subject: watched(id).about,
        }))
    }

    #[test]
    fn changes_lost_while_gathering_load_everything_again() {
        let (changes, received) = broadcast::channel(2);
        let mut watch = Watch {
            plugin: "notes".to_owned(),
            caller: Caller {
                scope: Scope::new("default"),
                tenant: TenantId::new("default"),
                zone: Zone::new("office"),
                identity: Identity::User("1".into()),
                read_only: false,
                is_guest: false,
                address: None,
                by_hand: None,
                agent_key: None,
                is_unattended: false,
            },
            watched: vec![watched("mine"), watched("shared")],
            following: Following {
                changes: received,
                missed: None,
            },
            is_back: false,
            up_to_date: Arc::default(),
        };
        for id in ["shared", "elsewhere", "elsewhere"] {
            changes.send(change(id)).expect("a receiver");
        }
        let mut found = BTreeSet::new();

        watch.gather(&mut found);

        assert_eq!(found, BTreeSet::from([0, 1]));
    }
}
