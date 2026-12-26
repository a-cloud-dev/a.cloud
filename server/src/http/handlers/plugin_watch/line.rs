use std::result::Result;
use std::time::Duration;

use acloud_api::{LiveClosed, LiveMemberView, LiveMessage, LiveOpView, LiveRoomRef};
use acloud_core::capabilities::RoomStanding;
use acloud_platform::{LiveOp, LiveRooms, Room};
use acloud_runtime::{Caller, Error, Identity};
use laravel::http::sse::{Event, Sender};
use laravel::prelude::*;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use crate::services::component_runtime::{ComponentRuntime, Flight, Place, RuntimeFailure};

const SENT_WITHIN: Duration = Duration::from_secs(10);

pub(super) struct Held {
    pub(super) room: Room,
    pub(super) member: String,
    pub(super) digest: String,
    pub(super) seen: i64,
    pub(super) write: bool,
    pub(super) place: Place,
}

pub(super) enum Seated {
    Kept,
    Gone,
    Unknown,
}

pub(super) struct Line<'a> {
    pub(super) plugin: &'a str,
    pub(super) caller: &'a Caller,
    pub(super) rooms: &'a LiveRooms,
    pub(super) runtime: &'a ComponentRuntime,
    pub(super) sender: &'a Sender,
}

pub(super) fn reference(room: &Room) -> LiveRoomRef {
    LiveRoomRef {
        kind: room.kind.clone(),
        id: room.id.clone(),
    }
}

pub(super) fn closed(room: &Room, reason: LiveClosed) -> LiveMessage {
    let room = reference(room);
    LiveMessage::Closed { room, reason }
}

pub(super) async fn while_held(over: &CancellationToken, work: impl Future<Output = bool>) -> bool {
    tokio::select! {
        biased;
        () = over.cancelled() => true,
        goes_on = work => goes_on,
    }
}

pub(super) fn views(ops: Vec<LiveOp>) -> Vec<LiveOpView> {
    ops.into_iter()
        .map(|op| LiveOpView {
            seq: op.seq,
            by: op.person.to_string(),
            batch: op.batch,
            data: op.data,
        })
        .collect()
}

impl Line<'_> {
    pub(super) fn person(&self) -> i64 {
        match &self.caller.identity {
            Identity::User(id) => id.parse().unwrap_or_default(),
            Identity::Service(_) => 0,
        }
    }

    pub(super) async fn send(&self, message: LiveMessage) -> bool {
        let sent = self.sender.send(Event::message(Json(message)));
        matches!(timeout(SENT_WITHIN, sent).await, Ok(Ok(())))
    }

    pub(super) async fn access(
        &self,
        room: &Room,
    ) -> Result<Option<(Flight, RoomStanding)>, RuntimeFailure> {
        let flight = self.runtime.flight().await?;
        let access = flight.room_access(self.plugin, self.caller, (&room.kind, &room.id));
        let (version, rights) = match access.await {
            Ok(found) => found,
            Err(RuntimeFailure::Call(Error::Denied(_)) | RuntimeFailure::NoEndpoint) => {
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let standing = RoomStanding { version, rights };
        Ok(rights.read.then_some((flight, standing)))
    }

    pub(super) async fn presence(&self, room: &Room) -> bool {
        let Ok(roster) = self.rooms.roster(room).await else {
            return false;
        };
        let members = roster
            .into_iter()
            .map(|one| LiveMemberView {
                member: one.member,
                person: one.person.to_string(),
                name: one.name,
                state: one.state,
            })
            .collect();
        let room = reference(room);
        self.send(LiveMessage::Presence { room, members }).await
    }

    pub(super) async fn newer(&self, held: &mut Held) -> bool {
        let Ok(ops) = self.rooms.ops_after(&held.room, held.seen).await else {
            return false;
        };
        let Some(last) = ops.last() else {
            return true;
        };
        held.seen = last.seq;
        let room = reference(&held.room);
        self.send(LiveMessage::Ops {
            room,
            ops: views(ops),
        })
        .await
    }

    pub(super) async fn rights(&self, room: &Room, write: bool) -> bool {
        let room = reference(room);
        self.send(LiveMessage::Rights { room, write }).await
    }

    pub(super) async fn seated(&self, held: &Held) -> Seated {
        let Ok(roster) = self.rooms.roster(&held.room).await else {
            return Seated::Unknown;
        };
        if roster.iter().all(|one| one.member != held.member) {
            return Seated::Gone;
        }
        if roster.len() > 1 {
            return Seated::Unknown;
        }
        match self.rooms.seen(&held.member).await {
            Ok(true) => Seated::Kept,
            Ok(false) => Seated::Gone,
            Err(_) => Seated::Unknown,
        }
    }

    pub(super) async fn signal(&self, held: &Held, (from, data): (&str, &str)) -> bool {
        let Some(data) = decoded(data).filter(|_| from != held.member) else {
            return true;
        };
        let (room, from) = (reference(&held.room), from.to_owned());
        self.send(LiveMessage::Signal { room, from, data }).await
    }

    pub(super) async fn ask(&self, room: &Room) -> bool {
        let room = reference(room);
        self.send(LiveMessage::Ask { room }).await
    }

    pub(super) async fn news(&self, held: &mut Held) -> bool {
        let over = held.place.over.clone();
        while_held(&over, self.newer(held)).await
    }

    pub(super) async fn dismiss(&self, mut held: Held, reason: LiveClosed) -> bool {
        if reason == LiveClosed::Updated && !self.news(&mut held).await {
            return false;
        }
        self.close(&held, reason).await
    }

    pub(super) async fn close(&self, held: &Held, reason: LiveClosed) -> bool {
        self.part(&held.room, &held.member, reason).await
    }

    pub(super) async fn refuse(&self, room: &Room, member: &str) -> bool {
        self.part(room, member, LiveClosed::Full).await
    }

    async fn part(&self, room: &Room, member: &str, reason: LiveClosed) -> bool {
        if let Err(error) = self.rooms.leave(member, self.person()).await {
            tracing::warn!(%error, "a member could not leave");
        }
        self.send(closed(room, reason)).await
    }
}

fn decoded(data: &str) -> Option<String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()?;
    String::from_utf8(bytes).ok()
}
