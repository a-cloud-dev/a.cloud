use std::fmt::{Debug, Formatter};
use std::time::Duration;

use async_nats::{Client, ConnectOptions, Event, ServerAddr};
use futures_util::StreamExt;
use tokio::sync::{OnceCell, broadcast, mpsc};
use tokio::time::timeout;

use super::{CHANNEL_CAPACITY, EventEnvelope, decode_envelope, resync};
use crate::error::{Error, Result};

const SCHEMES: [&str; 2] = ["nats://", "tls://"];
const ROUND_TRIP: &str = "acloud.round_trip";
const TIMEOUT: Duration = Duration::from_secs(5);

pub(super) struct Nats {
    address: ServerAddr,
    client: OnceCell<Client>,
    gaps: broadcast::Sender<()>,
}

impl Debug for Nats {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Nats")
            .field("host", &self.address.host())
            .field("port", &self.address.port())
            .finish_non_exhaustive()
    }
}

fn failed(error: impl std::fmt::Display) -> Error {
    Error::invalid("event_bus", error.to_string())
}

impl Nats {
    pub(super) fn at(url: &str) -> Result<Self> {
        if !SCHEMES.iter().any(|scheme| url.starts_with(scheme)) {
            return Err(Error::invalid(
                "event_bus",
                "EVENT_BUS_URL must start with nats:// or tls://, or be empty for PostgreSQL LISTEN/NOTIFY",
            ));
        }
        let address: ServerAddr = url
            .parse()
            .ok()
            .filter(|address: &ServerAddr| !address.host().is_empty())
            .ok_or_else(|| Error::invalid("event_bus", "EVENT_BUS_URL is not a NATS address"))?;
        Ok(Self {
            address,
            client: OnceCell::new(),
            gaps: broadcast::channel(CHANNEL_CAPACITY).0,
        })
    }

    fn options(&self) -> ConnectOptions {
        let options = ConnectOptions::new()
            .name("a.cloud")
            .connection_timeout(TIMEOUT)
            .request_timeout(Some(TIMEOUT))
            .retry_on_initial_connect()
            .max_reconnects(None);
        match (self.address.username(), self.address.password()) {
            (Some(user), Some(password)) => {
                options.user_and_password(user.to_owned(), password.to_owned())
            }
            (Some(token), None) => options.token(token.to_owned()),
            _ => options,
        }
    }

    async fn client(&self) -> Result<&Client> {
        self.client
            .get_or_try_init(|| async {
                let gaps = self.gaps.clone();
                self.options()
                    .event_callback(move |event| {
                        let gaps = gaps.clone();
                        async move { noticed(&event, &gaps) }
                    })
                    .connect(self.address.clone())
                    .await
                    .map_err(failed)
            })
            .await
    }

    pub(super) async fn publish(&self, channel: &str, payload: String) -> Result<()> {
        let sending = self
            .client()
            .await?
            .publish(channel.to_owned(), payload.into());
        timeout(TIMEOUT, sending)
            .await
            .map_err(|_| failed("NATS takes no more events"))?
            .map_err(failed)
    }

    pub(super) async fn subscribe(
        &self,
        channel: &str,
        tx: mpsc::Sender<EventEnvelope>,
    ) -> Result<()> {
        let mut gaps = self.gaps.subscribe();
        let client = self.client().await?.clone();
        let asking = client.subscribe(channel.to_owned());
        let mut events = timeout(TIMEOUT, asking)
            .await
            .map_err(|_| failed("NATS takes no more subscribers"))?
            .map_err(failed)?;
        let channel = channel.to_owned();
        tokio::spawn(async move {
            if tx
                .send(listening_again(&client, &channel).await)
                .await
                .is_err()
            {
                return;
            }
            loop {
                let event = tokio::select! {
                    () = tx.closed() => break,
                    event = events.next() => match event {
                        Some(event) => decode_envelope(&channel, &String::from_utf8_lossy(&event.payload)),
                        None => break,
                    },
                    gap = gaps.recv() => match gap {
                        Err(broadcast::error::RecvError::Closed) => break,
                        _ => listening_again(&client, &channel).await,
                    },
                };
                if tx.send(event).await.is_err() {
                    break;
                }
            }
        });
        Ok(())
    }
}

async fn listening_again(client: &Client, channel: &str) -> EventEnvelope {
    let _ = client.request(ROUND_TRIP, "".into()).await;
    resync(channel)
}

fn noticed(event: &Event, gaps: &broadcast::Sender<()>) {
    match event {
        Event::Connected | Event::SlowConsumer(_) => {
            let _ = gaps.send(());
        }
        Event::Disconnected | Event::ServerError(_) | Event::ClientError(_) => {
            tracing::warn!(%event, "the connection to NATS is disturbed");
        }
        _ => {}
    }
}

#[cfg(test)]
mod real;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_may_name_a_login_and_encryption() -> Result<()> {
        for (url, host, port) in [
            ("nats://bus", "bus", 4222),
            ("nats://bus.test:4333", "bus.test", 4333),
            ("tls://ada:hidden@bus.test", "bus.test", 4222),
        ] {
            let nats = Nats::at(url)?;
            assert_eq!((nats.address.host(), nats.address.port()), (host, port));
            assert!(!format!("{nats:?}").contains("hidden"));
        }
        for wrong in ["http://bus", "bus:4222", "nats://"] {
            assert!(Nats::at(wrong).is_err(), "{wrong}");
        }
        Ok(())
    }
}
