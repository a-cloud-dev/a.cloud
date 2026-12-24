use std::sync::{Arc, Weak};
use std::time::Duration;

use acloud_core::capabilities::{HeardNews, NewsFeed, PluginNews};
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use tokio_util::sync::CancellationToken;

use super::{Parts, Phase};
use crate::services::component_runtime::engine::Engine;

const RETRY: Duration = Duration::from_secs(1);

pub(super) async fn pass_on(engine: Weak<Engine>, stop: CancellationToken) {
    tokio::select! {
        biased;
        () = stop.cancelled() => {}
        () = hear(engine) => {}
    }
}

async fn hear(engine: Weak<Engine>) {
    while let Some(found) = engine.upgrade() {
        let feed = found.cloud.plugin_changes.news().await;
        drop(found);
        match feed {
            Ok(feed) => hear_all(&engine, feed).await,
            Err(error) => tracing::warn!(%error, "news for connections of apps wait"),
        }
        tokio::time::sleep(RETRY).await;
    }
}

async fn hear_all(engine: &Weak<Engine>, mut feed: NewsFeed) {
    let mut heard = HeardNews::Missed;
    while let Some(found) = engine.upgrade() {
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
