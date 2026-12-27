use std::sync::{Arc, Weak};
use std::time::Duration;

use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_platform::{HeardNews, NewsFeed, PluginNews};
use tokio_util::sync::CancellationToken;

use super::{Parts, Phase};
use crate::services::component_runtime::running::Core;

const RETRY: Duration = Duration::from_secs(1);

pub(super) async fn pass_on(core: Weak<Core>, stop: CancellationToken) {
    tokio::select! {
        biased;
        () = stop.cancelled() => {}
        () = hear(core) => {}
    }
}

async fn hear(core: Weak<Core>) {
    while let Some(found) = core.upgrade() {
        let feed = found.live.changes.news().await;
        drop(found);
        match feed {
            Ok(feed) => hear_all(&core, feed).await,
            Err(error) => tracing::warn!(%error, "news for connections of apps wait"),
        }
        tokio::time::sleep(RETRY).await;
    }
}

async fn hear_all(core: &Weak<Core>, mut feed: NewsFeed) {
    let mut heard = HeardNews::Missed;
    while let Some(found) = core.upgrade() {
        found.parts.tell(&heard);
        drop(found);
        match feed.next().await {
            Some(next) => heard = next,
            None => return,
        }
    }
}

impl Parts {
    fn tell(&self, heard: &HeardNews) {
        match heard {
            HeardNews::Missed => self.running().iter().for_each(|service| service.missed()),
            HeardNews::Told(news) => self.tell_one(news),
        }
    }

    fn tell_one(&self, news: &PluginNews) {
        if news.tenant != DEFAULT_COMPONENT_SCOPE {
            return;
        }
        let service = match self.entries().get(&news.plugin).map(|entry| &entry.phase) {
            Some(Phase::Running(service)) => Arc::clone(service),
            _ => return,
        };
        service.tell(&news.name, &news.text);
    }
}
