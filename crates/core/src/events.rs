use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use sqlx::postgres::{PgListener, PgPoolOptions};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::{OnceCell, mpsc};

use crate::error::{Error, Result};
use crate::secret::random_token;

pub const CHANNEL_PLUGINS_CHANGED: &str = "acloud_plugins_changed";
pub const CHANNEL_ACCESS_CHANGED: &str = "acloud_access_changed";
pub const CHANNEL_SUITE_EVENTS: &str = "acloud_suite_events";

const CHANNEL_CAPACITY: usize = 256;
const PG_LISTENER_CONNECTIONS: u32 = 4;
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
    PgListenNotify {
        queries: PgPool,
        listeners: OnceCell<PgPool>,
    },
    Nats {
        address: String,
    },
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
                listeners: OnceCell::new(),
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
            Backend::PgListenNotify { queries, listeners } => {
                let listeners = listeners
                    .get_or_init(|| async {
                        PgPoolOptions::new()
                            .max_connections(PG_LISTENER_CONNECTIONS)
                            .acquire_timeout(CONNECT_TIMEOUT)
                            .connect_lazy_with(queries.connect_options().as_ref().clone())
                    })
                    .await;
                let mut listener = tokio::select! {
                    _ = queries.close_event() => return Err(sqlx::Error::PoolClosed.into()),
                    connected = PgListener::connect_with(listeners) => connected?,
                };
                listener.listen(channel).await?;
                let channel_name = channel.to_owned();
                let closed = queries.close_event();
                tokio::spawn(async move {
                    tokio::select! {
                        _ = closed => {}
                        _ = tx.closed() => {}
                        () = async {
                            while let Ok(notification) = listener.recv().await {
                                let envelope = decode_envelope(&channel_name, notification.payload());
                                if tx.send(envelope).await.is_err() {
                                    break;
                                }
                            }
                        } => {}
                    }
                });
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
    use super::*;

    #[test]
    fn channel_validation_rejects_injection() {
        assert!(validate_channel(CHANNEL_PLUGINS_CHANGED).is_ok());
        assert!(validate_channel("acloud.zone_updates").is_ok());
        assert!(validate_channel("bad; DROP TABLE users").is_err());
        assert!(validate_channel("").is_err());
    }

    #[sqlx::test(migrations = false)]
    async fn postgres_listeners_leave_request_connections_available(pool: PgPool) -> Result<()> {
        let deadline = Duration::from_secs(3);
        let queries = PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(deadline)
            .connect_with(pool.connect_options().as_ref().clone())
            .await?;
        let bus = EventBus::postgres(queries.clone());
        let mut access = bus.subscribe(CHANNEL_ACCESS_CHANGED).await?;
        let mut plugins = bus.subscribe(CHANNEL_PLUGINS_CHANGED).await?;
        for (channel, receiver) in [
            (CHANNEL_ACCESS_CHANGED, &mut access),
            (CHANNEL_PLUGINS_CHANGED, &mut plugins),
        ] {
            bus.publish(channel, "changed").await?;
            let payload = tokio::time::timeout(deadline, receiver.recv())
                .await
                .ok()
                .flatten();
            assert_eq!(
                payload.as_ref().map(|message| message.payload.as_str()),
                Some("changed")
            );
        }
        queries.close().await;
        assert!(matches!(
            tokio::time::timeout(deadline, access.recv()).await,
            Ok(None)
        ));
        assert!(matches!(
            tokio::time::timeout(deadline, plugins.recv()).await,
            Ok(None)
        ));
        Ok(())
    }
}
