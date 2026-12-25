use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::capabilities::{LiveChange, now_millis};
use acloud_core::news::Heard;
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use laravel::http::sse::{Event, EventStream, Sender};
use laravel::prelude::*;
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::sync::watch;
use tokio::time::sleep;

use crate::http::{Failure, Result};
use crate::identity::login::DEVICE_KEY;
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;

const STREAM_LIFETIME: Duration = Duration::from_secs(300);
const GATHERING: Duration = Duration::from_millis(200);
const RECOUNT_GATHERING: Duration = Duration::from_secs(2);

struct Listener {
    runtime: ComponentRuntime,
    cloud: Cloud,
    user: i64,
    token: String,
}

pub(crate) async fn show(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    runtime: Inject<ComponentRuntime>,
) -> Result<EventStream> {
    let ended = || Failure::from(laravel::abort(401));
    let listener = Listener {
        runtime: ComponentRuntime::clone(&runtime),
        token: session.get::<String>(DEVICE_KEY).ok_or_else(ended)?,
        user: account.user.id,
        cloud: Cloud::clone(&cloud),
    };
    let heard = listener.cloud.news.follow(listener.user).await?;
    let changes = listener.cloud.plugin_changes.follow(now_millis()).await?;
    if !listener.stands().await {
        return Err(ended());
    }
    Ok(EventStream::channel(async move |sender| {
        tokio::select! {
            () = sender.closed() => {}
            () = sleep(STREAM_LIFETIME) => {}
            () = listener.pass_on(heard, &sender) => {}
            () = listener.recount(changes.changes, &sender) => {}
        }
        Ok(())
    })
    .without_end_event())
}

impl Listener {
    async fn stands(&self) -> bool {
        let sessions = &self.cloud.identity.sessions;
        sessions
            .stands(self.user, &self.token)
            .await
            .unwrap_or_default()
    }

    async fn pass_on(&self, mut heard: watch::Receiver<Heard>, sender: &Sender) {
        let mut last = *heard.borrow_and_update();
        let mut next = Some(Event::new("hello", "1"));
        loop {
            if let Some(event) = next.take()
                && sender.send(event).await.is_err()
            {
                return;
            }
            if heard.changed().await.is_err() {
                return;
            }
            if heard.borrow().checks == last.checks {
                sleep(GATHERING).await;
            }
            let now = *heard.borrow_and_update();
            if now.checks != last.checks && !self.stands().await {
                let _ = sender.send(Event::new("gone", "1")).await;
                return;
            }
            next = (now.news != last.news).then(|| Event::new("news", "1"));
            last = now;
        }
    }
}

type Changes = broadcast::Receiver<Option<Arc<LiveChange>>>;

impl Listener {
    async fn recount(&self, mut changes: Changes, sender: &Sender) {
        while let Some(mut changed) = next_changed(&mut changes).await {
            sleep(RECOUNT_GATHERING).await;
            while let Ok(change) = changes.try_recv() {
                changed.extend(change.and_then(plugin_of));
            }
            for plugin in self.counted_of(changed).await {
                if sender.send(Event::new("badge", plugin)).await.is_err() {
                    return;
                }
            }
        }
        std::future::pending::<()>().await;
    }

    async fn counted_of(&self, changed: BTreeSet<String>) -> Vec<String> {
        if changed.is_empty() {
            return Vec::new();
        }
        let counting = async { self.runtime.flight().await?.counting().await };
        let counting = counting.await.unwrap_or_default();
        changed
            .into_iter()
            .filter(|plugin| counting.contains(plugin))
            .collect()
    }
}

fn plugin_of(change: Arc<LiveChange>) -> Option<String> {
    (change.tenant == DEFAULT_COMPONENT_SCOPE).then(|| change.plugin.clone())
}

async fn next_changed(changes: &mut Changes) -> Option<BTreeSet<String>> {
    match changes.recv().await {
        Ok(change) => Some(change.and_then(plugin_of).into_iter().collect()),
        Err(RecvError::Lagged(_)) => Some(BTreeSet::new()),
        Err(RecvError::Closed) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use acloud_core::capabilities::LiveSubject;

    fn change(tenant: &str) -> Arc<LiveChange> {
        Arc::new(LiveChange {
            tenant: tenant.to_owned(),
            plugin: "mail".to_owned(),
            subject: LiveSubject {
                kind: "box".to_owned(),
                id: "1".to_owned(),
            },
        })
    }

    #[tokio::test]
    async fn only_changes_of_this_cloud_are_counted_again() {
        let (sender, mut changes) = broadcast::channel(4);
        let _ = sender.send(Some(change(DEFAULT_COMPONENT_SCOPE)));
        let _ = sender.send(Some(change("elsewhere")));

        let counted = next_changed(&mut changes).await;
        let other = next_changed(&mut changes).await;

        assert_eq!(counted, Some(BTreeSet::from(["mail".to_owned()])));
        assert_eq!(other, Some(BTreeSet::new()));
    }
}
