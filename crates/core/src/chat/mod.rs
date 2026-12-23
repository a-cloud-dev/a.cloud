mod account_data;
mod append;
mod backup_keys;
mod bell;
mod calls;
mod cross_signing;
mod device_lists;
mod devices;
mod event;
mod keys;
mod lifecycle;
mod media;
mod notice;
mod people;
mod push;
mod push_queue;
mod read;
mod receipts;
mod relations;
mod room;
mod server;
mod state;
mod to_device;
mod unread;

use std::sync::Arc;

use serde_json::Value;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};

use crate::blobs::Blobs;

pub use account_data::AccountData;
pub use append::{
    Appended, MAX_EVENT_BYTES, MemberChange, NewEvent, Notification, Redaction, Txn,
    check_event_size,
};
pub use backup_keys::{BackupKey, BackupStatus, BackupVersion};
pub use calls::CallSeat;
pub use cross_signing::KeySignature;
pub use devices::{Device, DeviceAuth, NewDevice};
pub use event::{Membership, StoredEvent};
pub use keys::{ClaimedKey, DeviceKeys, FallbackKey, OneTimeKey};
pub use media::Media;
pub use notice::{Listener, Notice, Wake};
pub(crate) use people::localpart;
pub use push::{NewPusher, PushRule, Pusher};
pub use push_queue::PushJob;
pub use read::{ChangedRoom, Direction, RoomListItem, Timeline, View};
pub use receipts::Receipt;
pub use relations::{RelationQuery, ThreadRoot};
pub use room::{EncryptionPolicy, NewRoom, RoomHead, RoomKind, RoomTx};
pub use server::{ServerName, SigningKey, derive_server_name, is_provisional_name};
pub use to_device::{ToDeviceDelivery, ToDeviceMessage};
pub use unread::{NotificationRow, UnreadCount};

#[derive(Clone)]
pub struct Chat {
    pub(crate) db: PgPool,
    pub(crate) blobs: Arc<Blobs>,
}

impl Chat {
    pub(crate) const fn new(db: PgPool, blobs: Arc<Blobs>) -> Self {
        Self { db, blobs }
    }
}

pub(crate) fn json_column(row: &PgRow, column: &str) -> sqlx::Result<Value> {
    let text: String = row.try_get(column)?;
    serde_json::from_str(&text).map_err(|error| sqlx::Error::Decode(Box::new(error)))
}
