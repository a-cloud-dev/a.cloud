pub(crate) mod changed;
mod changes;
mod news;
mod recent;
mod rooms;
pub(crate) mod wire;

use acloud_core::Cloud;

pub use changes::{Following, LiveChange, PluginChanges, now_millis};
pub use news::{HeardNews, NewsFeed, PluginNews};
pub use rooms::{
    Appended, Backlog, LIVE_ROOMS, LiveDocument, LiveDocuments, LiveMember, LiveOp, LiveRooms,
    MAX_BATCH_BYTES, MAX_BATCH_OPS, MAX_PRESENCE_BYTES, MAX_SIGNAL_BYTES, MAX_SNAPSHOT_BYTES,
    Membership, Room, RoomEvent, RoomNotice,
};

#[derive(Clone, Debug)]
pub struct LiveFeeds {
    pub rooms: LiveRooms,
    pub changes: PluginChanges,
}

impl LiveFeeds {
    pub fn new(cloud: &Cloud) -> Self {
        Self {
            rooms: LiveRooms::new(cloud.db.clone(), cloud.notices.clone()),
            changes: PluginChanges::new(cloud.notices.clone()),
        }
    }
}
