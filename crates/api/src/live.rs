use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LiveRoomRef {
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LiveSnapshot {
    #[ts(type = "number")]
    pub version: i64,
    pub data: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LiveOpView {
    #[ts(type = "number")]
    pub seq: i64,
    pub by: String,
    pub batch: String,
    pub data: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LiveMemberView {
    pub member: String,
    pub person: String,
    pub name: String,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "api.ts")]
pub enum LiveClosed {
    Revoked,
    Updated,
    Reverted,
    Full,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "t", rename_all = "lowercase")]
#[ts(export, export_to = "api.ts")]
pub enum LiveMessage {
    Joined {
        room: LiveRoomRef,
        member: String,
        #[ts(type = "number")]
        version: i64,
        write: bool,
        snapshot: Option<LiveSnapshot>,
        ops: Vec<LiveOpView>,
    },
    Ops {
        room: LiveRoomRef,
        ops: Vec<LiveOpView>,
    },
    Presence {
        room: LiveRoomRef,
        members: Vec<LiveMemberView>,
    },
    Signal {
        room: LiveRoomRef,
        from: String,
        data: String,
    },
    Rights {
        room: LiveRoomRef,
        write: bool,
    },
    Ask {
        room: LiveRoomRef,
    },
    Closed {
        room: LiveRoomRef,
        reason: LiveClosed,
    },
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LiveJoinRequest {
    pub stream: String,
    pub digest: String,
    #[ts(type = "number | null")]
    pub after: Option<i64>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LiveJoinAnswer {
    pub member: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LiveOpsRequest {
    pub member: String,
    #[ts(type = "number")]
    pub after: i64,
    pub batch: String,
    pub ops: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LiveOpsAnswer {
    pub outcome: LiveOutcome,
    #[ts(type = "number")]
    pub version: i64,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LivePresenceRequest {
    pub member: String,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LiveSignalRequest {
    pub member: String,
    pub data: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LiveSnapshotRequest {
    pub member: String,
    #[ts(type = "number")]
    pub version: i64,
    pub data: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
pub struct LiveLeaveRequest {
    pub member: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "api.ts")]
pub enum LiveOutcome {
    Stored,
    Behind,
    Full,
}
