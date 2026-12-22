use serde::Deserialize;
use serde_json::json;
use sqlx::postgres::PgListener;
use tokio::sync::mpsc;

use super::notices::{check_subjects, subjects};
use super::work::Effect;
use super::{Capabilities, CapabilityResult};

const CHANNEL: &str = "acloud_plugin_live";
const WAITING: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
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

pub(super) fn changed_effect(kind: &str, id: &str) -> CapabilityResult<Effect> {
    let about = [(kind.to_owned(), id.to_owned())];
    check_subjects(&about)?;
    let payload = json!({ "subject": subjects(&about)[0] });
    Ok(Effect::new("live", "live", None, payload))
}

impl Capabilities {
    pub async fn live_changes(&self) -> CapabilityResult<mpsc::Receiver<LiveChange>> {
        let mut listener = PgListener::connect_with(&self.db).await?;
        listener.listen(CHANNEL).await?;
        let (changes, received) = mpsc::channel(WAITING);
        tokio::spawn(async move {
            loop {
                let notification = match listener.recv().await {
                    Ok(notification) => notification,
                    Err(error) => {
                        tracing::error!(%error, "live changes are no longer received");
                        break;
                    }
                };
                match serde_json::from_str(notification.payload()) {
                    Ok(change) => {
                        if changes.send(change).await.is_err() {
                            break;
                        }
                    }
                    Err(error) => tracing::warn!(%error, "a live change could not be read"),
                }
            }
        });
        Ok(received)
    }
}
