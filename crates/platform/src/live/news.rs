use serde::Deserialize;
use tokio::sync::mpsc;

use super::changes::PluginChanges;
use acloud_core::events::EventEnvelope;

const CHANNEL: &str = "acloud_plugin_news";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PluginNews {
    pub tenant: String,
    pub plugin: String,
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeardNews {
    Told(PluginNews),
    Missed,
}

#[derive(Debug)]
pub struct NewsFeed {
    received: mpsc::Receiver<EventEnvelope>,
}

impl NewsFeed {
    pub async fn next(&mut self) -> Option<HeardNews> {
        self.received.recv().await.map(|envelope| read(&envelope))
    }
}

impl PluginChanges {
    pub async fn news(&self) -> acloud_base::Result<NewsFeed> {
        let received = self.events().subscribe(CHANNEL).await?;
        Ok(NewsFeed { received })
    }
}

fn read(envelope: &EventEnvelope) -> HeardNews {
    if envelope.payload.is_empty() {
        return HeardNews::Missed;
    }
    serde_json::from_str(&envelope.payload).map_or_else(
        |error| {
            tracing::warn!(%error, "news of an app could not be read");
            HeardNews::Missed
        },
        HeardNews::Told,
    )
}
