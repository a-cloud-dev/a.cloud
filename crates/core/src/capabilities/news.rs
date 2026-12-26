use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use super::live::PluginChanges;
use super::work::Effect;
use super::{CapabilityError, CapabilityResult};
use crate::events::EventEnvelope;

const CHANNEL: &str = "acloud_plugin_news";
const MAX_NAME_BYTES: usize = 200;
const MAX_TEXT_BYTES: usize = 4096;
const MAX_WRITTEN_BYTES: usize = 7000;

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
    pub async fn news(&self) -> crate::Result<NewsFeed> {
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

#[derive(Serialize)]
struct Written<'a> {
    name: &'a str,
    text: &'a str,
}

pub(super) fn told_effect(name: &str, text: &str) -> CapabilityResult<Effect> {
    let invalid = |message: &str| Err(CapabilityError::Invalid(message.to_owned()));
    if name.is_empty() || name.len() > MAX_NAME_BYTES {
        return invalid("a name to tell is 1 to 200 bytes");
    }
    if name.contains('\0') || text.contains('\0') {
        return invalid("news are text without zero bytes");
    }
    let payload = serde_json::json!(Written { name, text });
    if text.len() > MAX_TEXT_BYTES || payload.to_string().len() > MAX_WRITTEN_BYTES {
        return invalid("news are at most 4 KiB: store the rest and tell where it is");
    }
    Ok(Effect::new("tell", "tell", None, payload))
}
