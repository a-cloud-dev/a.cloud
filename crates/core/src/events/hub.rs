use std::collections::HashMap;
use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::{PgListener, PgPoolOptions};
use tokio::sync::{broadcast, mpsc, oneshot};

use super::{CHANNEL_CAPACITY, CONNECT_TIMEOUT, EventEnvelope, decode_envelope};
use crate::error::Result;

const RETRY: Duration = Duration::from_secs(1);

type Channels = HashMap<String, broadcast::Sender<EventEnvelope>>;

struct Join {
    channel: String,
    joined: oneshot::Sender<Result<broadcast::Receiver<EventEnvelope>>>,
}

#[derive(Clone, Debug)]
pub(super) struct Hub {
    joins: mpsc::Sender<Join>,
}

impl Hub {
    pub(super) async fn start(queries: &PgPool) -> Result<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(CONNECT_TIMEOUT)
            .connect_lazy_with(queries.connect_options().as_ref().clone());
        let listener = tokio::select! {
            _ = queries.close_event() => return Err(closed()),
            connected = PgListener::connect_with(&pool) => connected?,
        };
        let (joins, requests) = mpsc::channel(CHANNEL_CAPACITY);
        let queries = queries.clone();
        tokio::spawn(async move {
            tokio::select! {
                _ = queries.close_event() => {}
                () = serve(listener, requests) => {}
            }
        });
        Ok(Self { joins })
    }

    pub(super) async fn subscribe(
        &self,
        channel: &str,
        tx: mpsc::Sender<EventEnvelope>,
    ) -> Result<()> {
        let (joined, reply) = oneshot::channel();
        let join = Join {
            channel: channel.to_owned(),
            joined,
        };
        self.joins.send(join).await.map_err(|_| closed())?;
        let events = reply.await.map_err(|_| closed())??;
        tokio::spawn(forward(channel.to_owned(), events, tx, self.clone()));
        Ok(())
    }
}

fn closed() -> crate::error::Error {
    sqlx::Error::PoolClosed.into()
}

fn resync(channel: &str) -> EventEnvelope {
    EventEnvelope {
        channel: channel.to_owned(),
        payload: String::new(),
        origin: String::new(),
    }
}

async fn forward(
    channel: String,
    mut events: broadcast::Receiver<EventEnvelope>,
    tx: mpsc::Sender<EventEnvelope>,
    hub: Hub,
) {
    loop {
        let received = tokio::select! {
            () = tx.closed() => break,
            received = events.recv() => received,
        };
        let event = match received {
            Ok(event) => event,
            Err(broadcast::error::RecvError::Lagged(_)) => resync(&channel),
            Err(broadcast::error::RecvError::Closed) => break,
        };
        if tx.send(event).await.is_err() {
            break;
        }
    }
    drop(hub);
}

async fn serve(mut listener: PgListener, mut requests: mpsc::Receiver<Join>) {
    let mut channels = Channels::new();
    loop {
        tokio::select! {
            request = requests.recv() => {
                let Some(request) = request else { break };
                join(&mut listener, &mut channels, request).await;
            }
            received = listener.try_recv() => match received {
                Ok(Some(notification)) => deliver(&channels, notification.channel(), notification.payload()),
                Ok(None) => resync_all(&channels),
                Err(error) => {
                    tracing::warn!(%error, "the event listener lost its database connection");
                    reconnect(&mut listener, &channels).await;
                    resync_all(&channels);
                }
            }
        }
    }
}

async fn join(listener: &mut PgListener, channels: &mut Channels, request: Join) {
    let events = match channels.get(&request.channel) {
        Some(sender) => Ok(sender.subscribe()),
        None => match listener.listen(&request.channel).await {
            Ok(()) => {
                let (sender, events) = broadcast::channel(CHANNEL_CAPACITY);
                channels.insert(request.channel, sender);
                Ok(events)
            }
            Err(error) => Err(error.into()),
        },
    };
    let _ = request.joined.send(events);
}

async fn reconnect(listener: &mut PgListener, channels: &Channels) {
    loop {
        tokio::time::sleep(RETRY).await;
        let names = channels.keys().map(String::as_str);
        if listener.listen_all(names).await.is_ok() {
            return;
        }
    }
}

fn deliver(channels: &Channels, channel: &str, payload: &str) {
    if let Some(sender) = channels.get(channel) {
        let _ = sender.send(decode_envelope(channel, payload));
    }
}

fn resync_all(channels: &Channels) {
    for (channel, sender) in channels {
        let _ = sender.send(resync(channel));
    }
}
