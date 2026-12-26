use serde::{Deserialize, Serialize};
use ts_rs::{Config, ExportError, TS};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "api.ts")]
pub struct LiveRoomRef {
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export_to = "api.ts")]
pub struct LiveSnapshot {
    #[ts(type = "number")]
    pub version: i64,
    pub data: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export_to = "api.ts")]
pub struct LiveOpView {
    #[ts(type = "number")]
    pub seq: i64,
    pub by: String,
    pub batch: String,
    pub data: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export_to = "api.ts")]
pub struct LiveMemberView {
    pub member: String,
    pub person: String,
    pub name: String,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export_to = "api.ts")]
pub enum LiveClosed {
    Revoked,
    Updated,
    Reverted,
    Full,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "t", rename_all = "lowercase")]
#[ts(export_to = "api.ts")]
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
#[ts(export_to = "api.ts")]
pub struct LiveJoinRequest {
    pub stream: String,
    pub digest: String,
    #[ts(type = "number | null")]
    pub after: Option<i64>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export_to = "api.ts")]
pub struct LiveJoinAnswer {
    pub member: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export_to = "api.ts")]
pub struct LiveOpsRequest {
    pub member: String,
    #[ts(type = "number")]
    pub after: i64,
    pub batch: String,
    pub ops: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export_to = "api.ts")]
pub struct LiveOpsAnswer {
    pub outcome: LiveOutcome,
    #[ts(type = "number")]
    pub version: i64,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export_to = "api.ts")]
pub struct LivePresenceRequest {
    pub member: String,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export_to = "api.ts")]
pub struct LiveSignalRequest {
    pub member: String,
    pub data: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export_to = "api.ts")]
pub struct LiveSnapshotRequest {
    pub member: String,
    #[ts(type = "number")]
    pub version: i64,
    pub data: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export_to = "api.ts")]
pub struct LiveLeaveRequest {
    pub member: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export_to = "api.ts")]
pub enum LiveOutcome {
    Stored,
    Behind,
    Full,
}

pub fn export_live_types(config: &Config) -> Result<(), ExportError> {
    LiveRoomRef::export_all(config)?;
    LiveMessage::export_all(config)?;
    LiveJoinRequest::export_all(config)?;
    LiveJoinAnswer::export_all(config)?;
    LiveOpsRequest::export_all(config)?;
    LiveOpsAnswer::export_all(config)?;
    LivePresenceRequest::export_all(config)?;
    LiveSignalRequest::export_all(config)?;
    LiveSnapshotRequest::export_all(config)?;
    LiveLeaveRequest::export_all(config)?;
    Ok(())
}
