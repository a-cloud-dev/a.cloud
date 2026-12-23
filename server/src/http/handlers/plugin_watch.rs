use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::capabilities::{Following, LiveChange, LiveSubject, now_millis};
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
use tokio::time::{Instant, sleep, timeout_at};

use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::handlers::plugin_api::caller;
use crate::http::handlers::plugin_files::path_of;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;
use crate::support::plugin_page::Watched;

const LINK_MINUTES: i32 = 60;
const STREAM_LIFETIME: Duration = Duration::from_secs(300);
const GATHERING: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Serialize)]
pub struct Watching {
    url: String,
    key: String,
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
    if watched.is_empty() {
        return Ok(None);
    }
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
    }))
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(value).map_err(|error| Failure::from(laravel::Error::new(500, error)))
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
    let watch = Watch {
        following: cloud.plugin_changes.follow(about.drawn).await?,
        watched: about.watched,
        is_back: headers.contains_key("last-event-id"),
        plugin,
        caller,
    };
    let runtime = ComponentRuntime::clone(&runtime);
    Ok(EventStream::channel(async move |sender| {
        watch.run(&runtime, &sender).await;
        Ok(())
    })
    .without_end_event())
}

impl Watch {
    async fn run(mut self, runtime: &ComponentRuntime, sender: &Sender) {
        let hello = Event::new("hello", "").id(now_millis().to_string());
        if sender.send(hello).await.is_err() {
            return;
        }
        let first = if self.is_back {
            self.every()
        } else {
            self.matching(&self.following.missed)
        };
        let ends = Instant::now() + STREAM_LIFETIME;
        let mut changed = first;
        loop {
            if !changed.is_empty() && !self.report(runtime, &changed, sender).await {
                return;
            }
            let next = tokio::select! {
                () = sender.closed() => return,
                next = timeout_at(ends, self.changed()) => next,
            };
            match next {
                Ok(Some(found)) => changed = found,
                Ok(None) | Err(_) => return,
            }
        }
    }

    fn every(&self) -> BTreeSet<usize> {
        (0..self.watched.len()).collect()
    }

    async fn changed(&mut self) -> Option<BTreeSet<usize>> {
        let mut found = BTreeSet::new();
        while found.is_empty() {
            found = match self.following.changes.recv().await {
                Ok(Some(change)) => self.matching(&[change]),
                Ok(None) | Err(RecvError::Lagged(_)) => self.every(),
                Err(RecvError::Closed) => return None,
            };
        }
        sleep(GATHERING).await;
        self.gather(&mut found);
        Some(found)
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
