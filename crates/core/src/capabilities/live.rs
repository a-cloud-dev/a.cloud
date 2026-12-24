use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;
use tokio::sync::{OnceCell, broadcast};

use super::CapabilityResult;
use super::notices::{check_subjects, subjects};
use super::work::Effect;
use crate::events::{EventBus, EventEnvelope};

const CHANNEL: &str = "acloud_plugin_live";
const WAITING: usize = 1024;
const REMEMBERED_MILLIS: i64 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveSubject {
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LiveChange {
    pub tenant: String,
    pub plugin: String,
    pub subject: LiveSubject,
}

type Recent = Arc<Mutex<VecDeque<(i64, Arc<LiveChange>)>>>;

#[derive(Debug)]
struct Feed {
    changes: broadcast::Sender<Option<Arc<LiveChange>>>,
    recent: Recent,
}

pub struct Following {
    pub changes: broadcast::Receiver<Option<Arc<LiveChange>>>,
    pub missed: Vec<Arc<LiveChange>>,
}

#[derive(Clone, Debug)]
pub struct PluginChanges {
    events: EventBus,
    feed: Arc<OnceCell<Feed>>,
}

pub fn now_millis() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

impl PluginChanges {
    pub(crate) fn new(db: PgPool) -> Self {
        Self {
            events: EventBus::postgres(db),
            feed: Arc::new(OnceCell::new()),
        }
    }

    pub(super) fn events(&self) -> &EventBus {
        &self.events
    }

    pub async fn listen(&self) -> crate::Result<()> {
        self.feed().await.map(|_| ())
    }

    pub async fn follow(&self, since_millis: i64) -> crate::Result<Following> {
        let feed = self.feed().await?;
        let recent = feed.recent.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(Following {
            changes: feed.changes.subscribe(),
            missed: recent
                .iter()
                .filter(|(at, _)| *at >= since_millis)
                .map(|(_, change)| Arc::clone(change))
                .collect(),
        })
    }

    async fn feed(&self) -> crate::Result<&Feed> {
        self.feed
            .get_or_try_init(|| async {
                let mut received = self.events.subscribe(CHANNEL).await?;
                let (changes, _) = broadcast::channel(WAITING);
                let recent = Recent::default();
                let (sender, kept) = (changes.clone(), Arc::clone(&recent));
                tokio::spawn(async move {
                    while let Some(envelope) = received.recv().await {
                        pass_on(&envelope, &sender, &kept);
                    }
                });
                Ok(Feed { changes, recent })
            })
            .await
    }
}

fn pass_on(
    envelope: &EventEnvelope,
    changes: &broadcast::Sender<Option<Arc<LiveChange>>>,
    recent: &Recent,
) {
    if envelope.payload.is_empty() {
        let _ = changes.send(None);
        return;
    }
    let change: Arc<LiveChange> = match serde_json::from_str(&envelope.payload) {
        Ok(change) => Arc::new(change),
        Err(error) => {
            tracing::warn!(%error, "a live change could not be read");
            return;
        }
    };
    let now = now_millis();
    let mut recent = recent.lock().unwrap_or_else(PoisonError::into_inner);
    while recent
        .front()
        .is_some_and(|(at, _)| *at < now - REMEMBERED_MILLIS)
    {
        recent.pop_front();
    }
    recent.push_back((now, Arc::clone(&change)));
    let _ = changes.send(Some(change));
}

pub(super) fn changed_effect(kind: &str, id: &str) -> CapabilityResult<Effect> {
    let about = [(kind.to_owned(), id.to_owned())];
    check_subjects(&about)?;
    let payload = json!({ "subject": subjects(&about)[0] });
    Ok(Effect::new("live", "live", None, payload))
}
