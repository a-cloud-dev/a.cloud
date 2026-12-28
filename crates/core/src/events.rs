use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tokio::sync::{OnceCell, mpsc};

use crate::error::{Error, Result};
use crate::secret::random_token;
use hub::Hub;
use nats::Nats;

mod hub;
mod nats;

pub const CHANNEL_PLUGINS_CHANGED: &str = "acloud_plugins_changed";
pub const CHANNEL_SUITE_EVENTS: &str = "acloud_suite_events";

const CHANNEL_CAPACITY: usize = 256;
const MAX_PAYLOAD_BYTES: usize = 7_500;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventEnvelope {
    pub channel: String,
    pub payload: String,
    pub origin: String,
}

#[derive(Debug)]
enum Backend {
    PgListenNotify { queries: PgPool, hub: OnceCell<Hub> },
    Nats(Box<Nats>),
}

#[derive(Clone, Debug)]
pub struct EventBus {
    origin: String,
    backend: Arc<Backend>,
}

impl EventBus {
    pub fn postgres(db: PgPool) -> Self {
        Self {
            origin: random_token(8),
            backend: Arc::new(Backend::PgListenNotify {
                queries: db,
                hub: OnceCell::new(),
            }),
        }
    }

    pub fn from_url(notices: &Self, url: Option<&str>) -> Result<Self> {
        let Some(raw) = url.map(str::trim).filter(|value| !value.is_empty()) else {
            return Ok(notices.clone());
        };
        Ok(Self {
            origin: random_token(8),
            backend: Arc::new(Backend::Nats(Box::new(Nats::at(raw)?))),
        })
    }

    pub fn backend_name(&self) -> &'static str {
        match self.backend.as_ref() {
            Backend::PgListenNotify { .. } => "pg_listen_notify",
            Backend::Nats(_) => "nats",
        }
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub async fn publish(&self, channel: &str, payload: &str) -> Result<()> {
        validate_channel(channel)?;
        let envelope = EventEnvelope {
            channel: channel.to_owned(),
            payload: payload.to_owned(),
            origin: self.origin.clone(),
        };
        let encoded = serde_json::to_string(&envelope)
            .map_err(|error| Error::invalid("event_bus", error.to_string()))?;
        if encoded.len() > MAX_PAYLOAD_BYTES {
            return Err(Error::invalid("event_bus", "event payload too large"));
        }
        match self.backend.as_ref() {
            Backend::PgListenNotify { queries, .. } => {
                sqlx::query("SELECT pg_notify($1, $2)")
                    .bind(channel)
                    .bind(&encoded)
                    .execute(queries)
                    .await?;
                Ok(())
            }
            Backend::Nats(nats) => nats.publish(channel, encoded).await,
        }
    }

    pub async fn subscribe(&self, channel: &str) -> Result<mpsc::Receiver<EventEnvelope>> {
        validate_channel(channel)?;
        let (tx, rx) = mpsc::channel(CHANNEL_CAPACITY);
        match self.backend.as_ref() {
            Backend::PgListenNotify { queries, hub } => {
                let hub = hub.get_or_try_init(|| Hub::start(queries)).await?;
                hub.subscribe(channel, tx).await?;
                Ok(rx)
            }
            Backend::Nats(nats) => {
                nats.subscribe(channel, tx).await?;
                Ok(rx)
            }
        }
    }
}

fn validate_channel(channel: &str) -> Result<()> {
    let valid = !channel.is_empty()
        && channel.len() <= 63
        && channel
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.');
    if !valid {
        return Err(Error::invalid("event_bus", "invalid event channel name"));
    }
    Ok(())
}

fn decode_envelope(channel: &str, raw: &str) -> EventEnvelope {
    serde_json::from_str::<EventEnvelope>(raw).unwrap_or_else(|_| EventEnvelope {
        channel: channel.to_owned(),
        payload: raw.to_owned(),
        origin: String::new(),
    })
}

fn resync(channel: &str) -> EventEnvelope {
    EventEnvelope {
        channel: channel.to_owned(),
        payload: String::new(),
        origin: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sqlx::postgres::PgPoolOptions;

    use super::*;

    #[test]
    fn channel_validation_rejects_injection() {
        assert!(validate_channel(CHANNEL_PLUGINS_CHANGED).is_ok());
        assert!(validate_channel("acloud.zone_updates").is_ok());
        assert!(validate_channel("bad; DROP TABLE users").is_err());
        assert!(validate_channel("").is_err());
    }

    const DEADLINE: Duration = Duration::from_secs(3);

    async fn one_connection_pool(pool: &PgPool) -> Result<PgPool> {
        Ok(PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(DEADLINE)
            .connect_with(pool.connect_options().as_ref().clone())
            .await?)
    }

    async fn next_payload(receiver: &mut mpsc::Receiver<EventEnvelope>) -> Option<String> {
        tokio::time::timeout(DEADLINE, receiver.recv())
            .await
            .ok()
            .flatten()
            .map(|event| event.payload)
    }

    async fn listening_backends(pool: &PgPool) -> Result<Vec<i32>> {
        Ok(sqlx::query_scalar(
            "SELECT pid FROM pg_stat_activity \
             WHERE datname = current_database() AND query LIKE 'LISTEN%'",
        )
        .fetch_all(pool)
        .await?)
    }

    #[sqlx::test(migrations = false)]
    async fn any_number_of_subscribers_share_one_listener_connection(pool: PgPool) -> Result<()> {
        let queries = one_connection_pool(&pool).await?;
        let bus = EventBus::postgres(queries.clone());
        let channels = ["acloud_more", CHANNEL_PLUGINS_CHANGED, CHANNEL_SUITE_EVENTS];
        let mut receivers = Vec::new();
        for channel in channels.iter().cycle().take(12) {
            receivers.push((*channel, bus.subscribe(channel).await?));
        }
        for channel in channels {
            bus.publish(channel, channel).await?;
        }
        for (channel, receiver) in &mut receivers {
            assert_eq!(next_payload(receiver).await.as_deref(), Some(*channel));
        }
        assert_eq!(listening_backends(&pool).await?.len(), 1);
        queries.close().await;
        for (_, receiver) in &mut receivers {
            assert!(matches!(
                tokio::time::timeout(DEADLINE, receiver.recv()).await,
                Ok(None)
            ));
        }
        Ok(())
    }

    #[sqlx::test(migrations = false)]
    async fn a_lost_listener_reconnects_and_asks_subscribers_to_resync(pool: PgPool) -> Result<()> {
        let bus = EventBus::postgres(one_connection_pool(&pool).await?);
        let mut receiver = bus.subscribe(CHANNEL_PLUGINS_CHANGED).await?;
        for pid in listening_backends(&pool).await? {
            sqlx::query("SELECT pg_terminate_backend($1)")
                .bind(pid)
                .execute(&pool)
                .await?;
        }
        assert_eq!(next_payload(&mut receiver).await.as_deref(), Some(""));
        bus.publish(CHANNEL_PLUGINS_CHANGED, "after").await?;
        assert_eq!(next_payload(&mut receiver).await.as_deref(), Some("after"));
        Ok(())
    }
}
