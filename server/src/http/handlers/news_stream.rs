use std::collections::BTreeMap;
use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::news::Heard;
use laravel::http::sse::{Event, EventStream, Sender};
use laravel::prelude::*;
use tokio::sync::watch;
use tokio::time::sleep;

use crate::http::{Failure, Result};
use crate::identity::login::DEVICE_KEY;
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;

const STREAM_LIFETIME: Duration = Duration::from_secs(300);
const GATHERING: Duration = Duration::from_millis(200);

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
    if !listener.stands().await {
        return Err(ended());
    }
    Ok(EventStream::channel(async move |sender| {
        tokio::select! {
            () = sender.closed() => {}
            () = sleep(STREAM_LIFETIME) => {}
            () = listener.pass_on(heard, &sender) => {}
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
        let mut last = heard.borrow_and_update().clone();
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
            if is_unhurried(&heard.borrow(), &last) {
                sleep(GATHERING).await;
            }
            let now = heard.borrow_and_update().clone();
            if now.checks != last.checks && !self.stands().await {
                let _ = sender.send(Event::new("gone", "1")).await;
                return;
            }
            for (what, app) in self.told(&last, &now).await {
                if sender.send(Event::new(what, app)).await.is_err() {
                    return;
                }
            }
            if now.gaps != last.gaps
                && !self.counting().await.is_empty()
                && sender.send(Event::new("numbers", "1")).await.is_err()
            {
                return;
            }
            next = (now.news != last.news).then(|| Event::new("news", "1"));
            last = now;
        }
    }

    async fn counting(&self) -> Vec<String> {
        let counting = async { self.runtime.flight().await?.counting().await };
        counting.await.unwrap_or_default()
    }

    async fn told(&self, before: &Heard, now: &Heard) -> Vec<(&'static str, String)> {
        let editions = newly(&before.editions, &now.editions).cloned();
        let badges = self.counted(&before.badges, &now.badges).await;
        editions
            .map(|app| ("edition", app))
            .chain(badges.into_iter().map(|app| ("badge", app)))
            .collect()
    }

    async fn counted(
        &self,
        before: &BTreeMap<String, u64>,
        now: &BTreeMap<String, u64>,
    ) -> Vec<String> {
        let mut named = newly(before, now).peekable();
        if named.peek().is_none() {
            return Vec::new();
        }
        let counting = self.counting().await;
        named
            .filter(|app| counting.contains(app))
            .cloned()
            .collect()
    }
}

fn is_unhurried(now: &Heard, last: &Heard) -> bool {
    now.checks == last.checks && now.editions == last.editions
}

fn newly<'a>(
    before: &'a BTreeMap<String, u64>,
    now: &'a BTreeMap<String, u64>,
) -> impl Iterator<Item = &'a String> {
    now.iter()
        .filter(|(app, told)| before.get(*app) != Some(*told))
        .map(|(app, _)| app)
}
