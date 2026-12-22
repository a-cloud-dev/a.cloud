use std::time::Duration;

use sqlx::postgres::PgListener;
use sqlx::{PgConnection, PgPool};
use tokio::sync::broadcast;

use super::{Editing, NOTIFY_CHANNEL};
use crate::Result;

const CAPACITY: usize = 1024;
const RETRY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Op { file_id: i64, epoch: i64, seq: i64 },
    Reset { file_id: i64, epoch: i64 },
    Presence { file_id: i64 },
    Permissions,
    Resync,
}

impl Signal {
    fn parse(payload: &str) -> Option<Self> {
        let mut parts = payload.split(':');
        let kind = parts.next()?;
        let mut number = || parts.next()?.parse::<i64>().ok();
        match kind {
            "o" => Some(Self::Op {
                file_id: number()?,
                epoch: number()?,
                seq: number()?,
            }),
            "r" => Some(Self::Reset {
                file_id: number()?,
                epoch: number()?,
            }),
            "p" => Some(Self::Presence { file_id: number()? }),
            "m" => Some(Self::Permissions),
            _ => None,
        }
    }

    pub const fn file(&self) -> Option<i64> {
        match self {
            Self::Op { file_id, .. } | Self::Reset { file_id, .. } | Self::Presence { file_id } => {
                Some(*file_id)
            }
            Self::Permissions | Self::Resync => None,
        }
    }
}

pub(super) struct Hub {
    sender: broadcast::Sender<Signal>,
}

pub struct Subscription {
    receiver: broadcast::Receiver<Signal>,
}

impl Subscription {
    pub async fn next(&mut self) -> Signal {
        match self.receiver.recv().await {
            Ok(signal) => signal,
            Err(broadcast::error::RecvError::Lagged(_) | broadcast::error::RecvError::Closed) => {
                Signal::Resync
            }
        }
    }
}

pub(super) async fn notify(conn: &mut PgConnection, payload: &str) -> Result<()> {
    sqlx::query("SELECT pg_notify($1, $2)::text")
        .bind(NOTIFY_CHANNEL)
        .bind(payload)
        .fetch_one(conn)
        .await?;
    Ok(())
}

impl Hub {
    async fn start(db: PgPool) -> Result<Self> {
        let mut listener = PgListener::connect_with(&db).await?;
        listener.listen(NOTIFY_CHANNEL).await?;
        let (sender, _) = broadcast::channel(CAPACITY);
        let relay = sender.clone();
        tokio::spawn(async move {
            loop {
                match listener.recv().await {
                    Ok(notification) => {
                        if let Some(signal) = Signal::parse(notification.payload()) {
                            let _ = relay.send(signal);
                        }
                    }
                    Err(_) => {
                        if db.is_closed() {
                            break;
                        }
                        tokio::time::sleep(RETRY).await;
                        let _ = relay.send(Signal::Resync);
                    }
                }
            }
        });
        Ok(Self { sender })
    }
}

impl Editing {
    pub async fn subscribe(&self) -> Result<Subscription> {
        let hub = self
            .hub
            .get_or_try_init(|| Hub::start(self.db.clone()))
            .await?;
        Ok(Subscription {
            receiver: hub.sender.subscribe(),
        })
    }
}

pub async fn announce_permissions(conn: &mut PgConnection) -> Result<()> {
    notify(conn, "m").await
}
