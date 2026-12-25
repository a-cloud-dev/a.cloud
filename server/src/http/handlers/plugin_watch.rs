mod feed;
mod line;
mod pace;
mod rooms;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::capabilities::{Following, LiveChange, LiveSubject, now_millis};
use acloud_core::identity::SessionKey;
use acloud_core::secret::random_token;
use acloud_runtime::{Caller, Identity};
use axum::Extension;
use axum::http::HeaderMap;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::http::sse::{Event, EventStream, Sender};
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast::error::{RecvError, TryRecvError};
use tokio::sync::mpsc;
use tokio::time::{Instant, interval, sleep, sleep_until};

use self::feed::Feed;
use self::line::Line;
use self::pace::Pace;
use self::rooms::Rooms;

use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::handlers::plugin_api::caller;
use crate::http::handlers::plugin_files::path_of;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::identity::login::DEVICE_KEY;
use crate::services::component_runtime::{ComponentRuntime, Unheld, Visitor};
use crate::support::Account;
use crate::support::plugin_page::Watched;

const LINK_MINUTES: i32 = 60;
const STREAM_LIFETIME: Duration = Duration::from_secs(300);
const SWEEP: Duration = Duration::from_secs(10);
const STREAM_NAME: usize = 24;

#[derive(Debug, Clone, Serialize)]
pub struct Watching {
    url: String,
    key: String,
    watches: bool,
}

#[derive(Serialize, Deserialize)]
struct About {
    drawn: i64,
    watched: Vec<Watched>,
}

#[derive(Serialize)]
struct Again {
    only: Vec<String>,
}

pub(super) async fn address(
    plugin: &str,
    caller: &Caller,
    drawn: i64,
    watched: &[Watched],
) -> Result<Option<Watching>> {
    let Identity::User(viewer) = &caller.identity else {
        return Ok(None);
    };
    laravel::resolve::<Cloud>()
        .await?
        .plugin_changes
        .listen()
        .await?;
    let about = About {
        drawn,
        watched: watched.to_vec(),
    };
    let encoded = URL_SAFE_NO_PAD.encode(encode(&about)?);
    let parameters = (plugin, &**viewer, encoded.as_str());
    let signed = laravel::url::temporary_signed_route(stream, LINK_MINUTES.minutes(), parameters)?;
    Ok(Some(Watching {
        url: path_of(&signed)?,
        key: blake3::hash(&encode(&about.watched)?).to_hex().to_string(),
        watches: !about.watched.is_empty(),
    }))
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(value).map_err(|error| Failure::from(laravel::Error::new(500, error)))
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
}

pub(crate) async fn stream(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, viewer, about)): Params<(String, String, String)>,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
    session: Session,
    headers: HeaderMap,
) -> Result<EventStream> {
    let caller = caller(&account, &zone);
    let gone = || Failure::from(laravel::abort(404));
    if !matches!(&caller.identity, Identity::User(user) if **user == *viewer) {
        return Err(gone());
    }
    let about: About = URL_SAFE_NO_PAD
        .decode(about)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or_else(gone)?;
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
    let place = flight
        .hold_stream(&plugin, visitor, decided)
        .map_err(|unheld| match unheld {
            Unheld::NoPerson => gone(),
            Unheld::TooMany => Failure::from(laravel::abort(429)),
        })?;
    drop(flight);
    let watch = Watch {
        following: cloud.plugin_changes.follow(about.drawn).await?,
        watched: about.watched,
        is_back: headers.contains_key("last-event-id"),
        plugin,
        caller,
    };
    let notices = cloud.live_rooms.follow().await?;
    let runtime = ComponentRuntime::clone(&runtime);
    let cloud = Cloud::clone(&cloud);
    Ok(EventStream::channel(async move |sender| {
        laravel::task::background(async move {
            let over = place.over.clone();
            let mut rooms = Rooms::new(random_token(STREAM_NAME), place);
            let feed = Feed { notices, verdicts };
            let is_withdrawn = tokio::select! {
                biased;
                () = over.cancelled() => true,
                () = watch.run((&cloud, &runtime), (&mut rooms, feed), &sender) => false,
            };
            if is_withdrawn {
                rooms.withdraw(&sender).await;
            }
            drop(sender);
            rooms.end(&cloud).await;
            Ok(())
        })
    })
    .without_end_event())
}

impl Watch {
    async fn run(
        mut self,
        (cloud, runtime): (&Cloud, &ComponentRuntime),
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
            self.matching(&self.following.missed)
        };
        if !first.is_empty() && !self.report(runtime, &first, sender).await {
            return;
        }
        let line = Line {
            plugin: &self.plugin.clone(),
            caller: &self.caller.clone(),
            rooms: &cloud.live_rooms,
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

    async fn report(
        &self,
        runtime: &ComponentRuntime,
        changed: &BTreeSet<usize>,
        sender: &Sender,
    ) -> bool {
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
            },
            watched: vec![watched("mine"), watched("shared")],
            following: Following {
                changes: received,
                missed: Vec::new(),
            },
            is_back: false,
        };
        for id in ["shared", "elsewhere", "elsewhere"] {
            changes.send(change(id)).expect("a receiver");
        }
        let mut found = BTreeSet::new();

        watch.gather(&mut found);

        assert_eq!(found, BTreeSet::from([0, 1]));
    }
}
