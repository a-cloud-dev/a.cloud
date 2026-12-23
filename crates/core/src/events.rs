use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::{OnceCell, mpsc};

use crate::error::{Error, Result};
use crate::secret::random_token;
use hub::Hub;

mod hub;
mod node_listener;

pub(crate) use node_listener::NodeListener;

pub const CHANNEL_PLUGINS_CHANGED: &str = "acloud_plugins_changed";
pub const CHANNEL_ACCESS_CHANGED: &str = "acloud_access_changed";
pub const CHANNEL_SUITE_EVENTS: &str = "acloud_suite_events";

const CHANNEL_CAPACITY: usize = 256;
const MAX_PAYLOAD_BYTES: usize = 7_500;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventEnvelope {
    pub channel: String,
    pub payload: String,
    pub origin: String,
}

#[derive(Clone, Debug)]
enum Backend {
    PgListenNotify { queries: PgPool, hub: OnceCell<Hub> },
    Nats { address: String },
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

    pub fn from_url(db: PgPool, url: Option<&str>) -> Result<Self> {
        let Some(raw) = url.map(str::trim).filter(|value| !value.is_empty()) else {
            return Ok(Self::postgres(db));
        };
        if let Some(rest) = raw.strip_prefix("nats://") {
            let host_port = rest.split('/').next().unwrap_or_default().trim();
            if host_port.is_empty() {
                return Err(Error::invalid("event_bus", "NATS address is empty"));
            }
            let address = if host_port.contains(':') {
                host_port.to_owned()
            } else {
                format!("{host_port}:4222")
            };
            return Ok(Self {
                origin: random_token(8),
                backend: Arc::new(Backend::Nats { address }),
            });
        }
        Err(Error::invalid(
            "event_bus",
            "EVENT_BUS_URL must start with nats:// or be empty for PostgreSQL LISTEN/NOTIFY",
        ))
    }

    pub fn backend_name(&self) -> &'static str {
        match self.backend.as_ref() {
            Backend::PgListenNotify { .. } => "pg_listen_notify",
            Backend::Nats { .. } => "nats",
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
            Backend::Nats { address } => nats_publish(address, channel, encoded.as_bytes()).await,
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
            Backend::Nats { address } => {
                let address = address.clone();
                let subject = channel.to_owned();
                let mut stream = connect_nats(&address).await?;
                let sub = format!("SUB {subject} 1\r\n");
                stream.write_all(sub.as_bytes()).await?;
                tokio::spawn(async move {
                    let _ = nats_read_loop(stream, &subject, tx).await;
                });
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

async fn connect_nats(address: &str) -> Result<TcpStream> {
    let mut stream = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(address))
        .await
        .map_err(|_| Error::invalid("event_bus", "NATS connection timed out"))??;
    let connect = b"CONNECT {\"verbose\":false,\"pedantic\":false,\"lang\":\"rust\"}\r\n";
    stream.write_all(connect).await?;
    Ok(stream)
}

async fn nats_publish(address: &str, subject: &str, payload: &[u8]) -> Result<()> {
    let mut stream = connect_nats(address).await?;
    let header = format!("PUB {subject} {}\r\n", payload.len());
    stream.write_all(header.as_bytes()).await?;
    stream.write_all(payload).await?;
    stream.write_all(b"\r\nPING\r\n").await?;
    stream.flush().await?;
    Ok(())
}

async fn nats_read_loop(
    stream: TcpStream,
    channel: &str,
    tx: mpsc::Sender<EventEnvelope>,
) -> std::io::Result<()> {
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).await? == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed == "PING" {
            write_half.write_all(b"PONG\r\n").await?;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("MSG ")
            && let Some(bytes_len) = rest
                .split_whitespace()
                .last()
                .and_then(|value| value.parse::<usize>().ok())
            && bytes_len <= MAX_PAYLOAD_BYTES
        {
            let mut body = vec![0_u8; bytes_len + 2];
            reader.read_exact(&mut body).await?;
            let raw = String::from_utf8_lossy(&body[..bytes_len]);
            if tx.send(decode_envelope(channel, &raw)).await.is_err() {
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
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
        let channels = [
            CHANNEL_ACCESS_CHANGED,
            CHANNEL_PLUGINS_CHANGED,
            CHANNEL_SUITE_EVENTS,
        ];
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
