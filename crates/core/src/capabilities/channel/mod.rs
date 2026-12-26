mod documents;
mod members;
mod plugin;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use tokio::sync::{OnceCell, broadcast};

pub use documents::{Appended, Backlog, LiveDocument, LiveOp};
pub use members::{LiveMember, Membership};
pub use plugin::LiveDocuments;

use crate::access::Access;
use crate::events::EventBus;
use crate::iam::Iam;

pub const LIVE_ROOMS: &str = "acloud_plugin_rooms";
const RIGHTS_CHANNELS: [&str; 2] = ["acloud_plugin_room_rights", "acloud_plugin_rights"];

pub const MAX_BATCH_OPS: usize = 100;
pub const MAX_BATCH_BYTES: usize = 64 * 1024;
pub const MAX_PRESENCE_BYTES: usize = 2048;
pub const MAX_SIGNAL_BYTES: usize = 4096;
pub const MAX_SNAPSHOT_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_LOG_OPS: i64 = 10_000;
pub const MAX_LOG_BYTES: i64 = 8 * 1024 * 1024;
const MAX_MEMBERS: i64 = 100;
const MAX_OF_PERSON_IN_ROOM: i64 = 8;
const MAX_OF_STREAM: i64 = 32;
const MAX_OF_PERSON: i64 = 256;
const WAITING: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Room {
    pub tenant: String,
    pub plugin: String,
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomEvent {
    Joined {
        member: String,
        stream: String,
        after: Option<i64>,
    },
    Ops {
        version: i64,
    },
    Presence,
    Left {
        member: String,
    },
    Signal {
        from: String,
        data: String,
    },
    Reverted,
    Seeded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomNotice {
    pub room: Room,
    pub event: RoomEvent,
}

fn pass_on(payload: &str, notices: &broadcast::Sender<Option<Arc<RoomNotice>>>) {
    if payload.is_empty() {
        let _ = notices.send(None);
        return;
    }
    match serde_json::from_str(payload) {
        Ok(notice) => drop(notices.send(Some(Arc::new(notice)))),
        Err(error) => tracing::warn!(%error, "a room notice could not be read"),
    }
}

#[derive(Clone, Debug)]
pub struct LiveRooms {
    db: PgPool,
    events: EventBus,
    feed: Arc<OnceCell<broadcast::Sender<Option<Arc<RoomNotice>>>>>,
    rights: Arc<OnceCell<broadcast::Sender<()>>>,
}

impl LiveRooms {
    pub(crate) fn new(db: PgPool, events: EventBus) -> Self {
        Self {
            events,
            db,
            feed: Arc::new(OnceCell::new()),
            rights: Arc::new(OnceCell::new()),
        }
    }

    pub async fn follow(&self) -> crate::Result<broadcast::Receiver<Option<Arc<RoomNotice>>>> {
        let feed = self
            .feed
            .get_or_try_init(|| async {
                let mut received = self.events.subscribe(LIVE_ROOMS).await?;
                let (notices, _) = broadcast::channel(WAITING);
                let sender = notices.clone();
                tokio::spawn(async move {
                    while let Some(envelope) = received.recv().await {
                        pass_on(&envelope.payload, &sender);
                    }
                });
                Ok::<_, crate::Error>(notices)
            })
            .await?;
        Ok(feed.subscribe())
    }

    pub async fn follow_rights(
        &self,
        iam: &Iam,
        access: &Access,
    ) -> crate::Result<broadcast::Receiver<()>> {
        let changes = self
            .rights
            .get_or_try_init(|| async {
                let (changes, _) = broadcast::channel(1);
                for channel in RIGHTS_CHANNELS {
                    let mut received = self.events.subscribe(channel).await?;
                    let sender = changes.clone();
                    let (iam, access) = (iam.clone(), access.clone());
                    tokio::spawn(async move {
                        while received.recv().await.is_some() {
                            iam.invalidate();
                            access.invalidate();
                            let _ = sender.send(());
                        }
                    });
                }
                Ok::<_, crate::Error>(changes)
            })
            .await?;
        Ok(changes.subscribe())
    }

    pub async fn welcome(
        &self,
        room: &Room,
        member: &str,
        stream: &str,
        after: Option<i64>,
    ) -> crate::Result<()> {
        let event = RoomEvent::Joined {
            member: member.to_owned(),
            stream: stream.to_owned(),
            after,
        };
        self.announce(room, event).await
    }

    async fn announce(&self, room: &Room, event: RoomEvent) -> crate::Result<()> {
        let notice = RoomNotice {
            room: room.clone(),
            event,
        };
        let payload = serde_json::to_string(&notice)
            .map_err(|error| crate::Error::invalid("live", error.to_string()))?;
        self.events.publish(LIVE_ROOMS, &payload).await
    }
}

pub const FORGET: [&str; 2] = [
    "DELETE FROM plugin_live_members WHERE plugin_id = $1",
    "DELETE FROM plugin_live_documents WHERE plugin_id = $1",
];

pub async fn forget(c: &mut PgConnection, app: &str) -> crate::Result<()> {
    for statement in FORGET {
        sqlx::query(statement).bind(app).execute(&mut *c).await?;
    }
    Ok(())
}
