use sqlx::PgConnection;

use super::Chat;
use crate::Result;
use crate::events::NodeListener;

pub(crate) const CHANNEL: &str = "chat";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Event { room_id: String, stream_pos: i64 },
    Receipt { room_id: String, stream_pos: i64 },
    ToDevice { user_id: i64 },
    DeviceList { user_id: i64 },
    AccountData { user_id: i64 },
}

impl Notice {
    pub fn payload(&self) -> String {
        match self {
            Self::Event {
                room_id,
                stream_pos,
            } => format!("{room_id}:{stream_pos}"),
            Self::Receipt {
                room_id,
                stream_pos,
            } => format!("receipt:{room_id}:{stream_pos}"),
            Self::ToDevice { user_id } => format!("to_device:{user_id}"),
            Self::DeviceList { user_id } => format!("device_list:{user_id}"),
            Self::AccountData { user_id } => format!("account:{user_id}"),
        }
    }

    pub fn parse(payload: &str) -> Option<Self> {
        if let Some(rest) = payload.strip_prefix("receipt:") {
            let (room_id, position) = rest.rsplit_once(':')?;
            return Some(Self::Receipt {
                room_id: room_id.to_owned(),
                stream_pos: position.parse().ok()?,
            });
        }
        if let Some(rest) = payload.strip_prefix("to_device:") {
            return Some(Self::ToDevice {
                user_id: rest.parse().ok()?,
            });
        }
        if let Some(rest) = payload.strip_prefix("device_list:") {
            return Some(Self::DeviceList {
                user_id: rest.parse().ok()?,
            });
        }
        if let Some(rest) = payload.strip_prefix("account:") {
            return Some(Self::AccountData {
                user_id: rest.parse().ok()?,
            });
        }
        let (room_id, position) = payload.rsplit_once(':')?;
        room_id.starts_with('!').then_some(())?;
        Some(Self::Event {
            room_id: room_id.to_owned(),
            stream_pos: position.parse().ok()?,
        })
    }
}

pub(crate) async fn publish(conn: &mut PgConnection, notice: &Notice) -> Result<()> {
    sqlx::query("SELECT pg_notify($1, $2)::text")
        .bind(CHANNEL)
        .bind(notice.payload())
        .fetch_one(conn)
        .await?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wake {
    Notice(Notice),
    Resync,
}

pub struct Listener {
    inner: NodeListener,
}

impl Listener {
    pub async fn next(&mut self) -> Result<Wake> {
        loop {
            match self.inner.try_recv().await? {
                None => return Ok(Wake::Resync),
                Some(notification) => {
                    if let Some(notice) = Notice::parse(notification.payload()) {
                        return Ok(Wake::Notice(notice));
                    }
                }
            }
        }
    }
}

impl Chat {
    pub async fn listen(&self) -> Result<Listener> {
        let inner = NodeListener::connect(&self.db, &[CHANNEL]).await?;
        Ok(Listener { inner })
    }
}
