use std::sync::Arc;
use std::time::Duration;

use acloud_api::{LiveClosed, LiveMemberView, LiveMessage, LiveOpView, LiveRoomRef, LiveSnapshot};
use acloud_core::Cloud;
use acloud_core::capabilities::{LiveOp, LiveRooms, Room, RoomEvent, RoomNotice, RoomRights};
use acloud_runtime::{Caller, Identity};
use laravel::http::sse::{Event, Sender};
use laravel::prelude::*;
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::Instant;

use crate::services::component_runtime::ComponentRuntime;

const KEEP_EVERY_SWEEPS: u32 = 10;
const ASK_EVERY_SWEEPS: u32 = 20;
const CHECK_UNASKED_EVERY_SWEEPS: u32 = 10;

pub(super) type Notices = broadcast::Receiver<Option<Arc<RoomNotice>>>;

struct Held {
    room: Room,
    member: String,
    digest: String,
    seen: i64,
    write: bool,
}

pub(super) struct Rooms {
    pub(super) stream: String,
    held: Vec<Held>,
    due: Due,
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

fn views(ops: Vec<LiveOp>) -> Vec<LiveOpView> {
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
    fn person(&self) -> i64 {
        match &self.caller.identity {
            Identity::User(id) => id.parse().unwrap_or_default(),
            Identity::Service(_) => 0,
        }
    }

    async fn send(&self, message: LiveMessage) -> bool {
        self.sender
            .send(Event::message(Json(message)))
            .await
            .is_ok()
    }

    async fn access(&self, room: &Room) -> Option<(String, RoomRights)> {
        let flight = self.runtime.flight().await.ok()?;
        flight
            .room_access(self.plugin, self.caller, (&room.kind, &room.id))
            .await
            .ok()
            .filter(|(_, rights)| rights.read)
    }

    async fn presence(&self, room: &Room) -> bool {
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

    async fn newer(&self, held: &mut Held) -> bool {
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

    async fn standing(&self, held: &Held) -> Standing {
        match self.access(&held.room).await {
            None => Standing::Lost(LiveClosed::Revoked),
            Some((digest, _)) if digest != held.digest => Standing::Lost(LiveClosed::Updated),
            Some((_, rights)) => Standing::Writes(rights.write),
        }
    }

    async fn rights(&self, room: &Room, write: bool) -> bool {
        let room = reference(room);
        self.send(LiveMessage::Rights { room, write }).await
    }

    async fn keeps_alone(&self, held: &Held) -> bool {
        let Ok(roster) = self.rooms.roster(&held.room).await else {
            return false;
        };
        let is_alone = roster.iter().all(|other| other.member == held.member);
        is_alone && self.rooms.seen(&held.member).await.unwrap_or_default()
    }

    async fn ask(&self, room: &Room) -> bool {
        let room = reference(room);
        self.send(LiveMessage::Ask { room }).await
    }

    async fn dismiss(&self, mut held: Held, reason: LiveClosed) -> bool {
        if reason == LiveClosed::Updated && !self.newer(&mut held).await {
            return false;
        }
        self.close(&held, reason).await
    }

    async fn close(&self, held: &Held, reason: LiveClosed) -> bool {
        if let Err(error) = self.rooms.leave(&held.member, self.person()).await {
            tracing::warn!(%error, "a member could not leave");
        }
        let room = reference(&held.room);
        self.send(LiveMessage::Closed { room, reason }).await
    }
}

enum Standing {
    Lost(LiveClosed),
    Writes(bool),
}

#[derive(Default)]
struct Due {
    sweeps: u32,
    asked: Option<Instant>,
}

impl Due {
    fn ask(&mut self, at: Instant) {
        self.asked.get_or_insert(at);
    }

    fn next(&mut self) -> bool {
        self.sweeps = self.sweeps.wrapping_add(1);
        let is_unasked = self.sweeps.is_multiple_of(CHECK_UNASKED_EVERY_SWEEPS);
        self.asked.take().is_some() || is_unasked
    }
}

impl Rooms {
    pub(super) fn new(stream: String) -> Self {
        Self {
            stream,
            held: Vec::new(),
            due: Due::default(),
        }
    }

    pub(super) async fn receive(
        &mut self,
        line: &Line<'_>,
        notice: std::result::Result<Option<Arc<RoomNotice>>, RecvError>,
    ) -> bool {
        match notice {
            Ok(Some(notice)) => self.heard(line, &notice).await,
            Ok(None) | Err(RecvError::Lagged(_)) => self.resync(line).await,
            Err(RecvError::Closed) => false,
        }
    }

    async fn heard(&mut self, line: &Line<'_>, notice: &RoomNotice) -> bool {
        if notice.room.tenant != line.caller.tenant.as_str() || notice.room.plugin != line.plugin {
            return true;
        }
        if let RoomEvent::Joined {
            member,
            stream,
            after,
        } = &notice.event
        {
            return *stream != self.stream || self.admit(line, &notice.room, member, *after).await;
        }
        let Some(index) = self.held.iter().position(|held| held.room == notice.room) else {
            return true;
        };
        match &notice.event {
            RoomEvent::Ops { .. } => line.newer(&mut self.held[index]).await,
            RoomEvent::Presence => line.presence(&notice.room).await,
            RoomEvent::Signal { from, data } if *from != self.held[index].member => {
                let room = reference(&notice.room);
                let from = from.clone();
                match decoded(data) {
                    Some(data) => line.send(LiveMessage::Signal { room, from, data }).await,
                    None => true,
                }
            }
            RoomEvent::Reverted => {
                let held = self.held.remove(index);
                line.close(&held, LiveClosed::Reverted).await
            }
            RoomEvent::Seeded => {
                let member = self.held[index].member.clone();
                self.admit(line, &notice.room, &member, None).await
            }
            RoomEvent::Signal { .. } | RoomEvent::Joined { .. } => true,
        }
    }

    async fn admit(
        &mut self,
        line: &Line<'_>,
        room: &Room,
        member: &str,
        after: Option<i64>,
    ) -> bool {
        let Ok(Some(held)) = line.rooms.member(member).await else {
            return true;
        };
        if held.person != line.person() || held.room != *room {
            return true;
        }
        let Some((_, rights)) = line.access(room).await else {
            return true;
        };
        let Ok(backlog) = line.rooms.backlog(room, after).await else {
            return false;
        };
        let start = backlog
            .snapshot
            .as_ref()
            .map_or_else(|| after.unwrap_or_default(), |(version, _)| *version);
        let seen = backlog.ops.last().map_or(start, |op| op.seq);
        self.held.retain(|other| other.room != *room);
        self.held.push(Held {
            room: room.clone(),
            member: member.to_owned(),
            digest: held.digest,
            seen,
            write: rights.write,
        });
        let joined = LiveMessage::Joined {
            room: reference(room),
            member: member.to_owned(),
            version: backlog.version,
            write: rights.write,
            snapshot: backlog
                .snapshot
                .map(|(version, data)| LiveSnapshot { version, data }),
            ops: views(backlog.ops),
        };
        line.send(joined).await && line.presence(room).await
    }

    async fn resync(&mut self, line: &Line<'_>) -> bool {
        for held in &mut self.held {
            if !line.newer(held).await || !line.presence(&held.room).await {
                return false;
            }
        }
        true
    }

    pub(super) fn ask(
        &mut self,
        changed: std::result::Result<(), RecvError>,
        settling: Duration,
    ) -> bool {
        self.due.ask(Instant::now() + settling);
        !matches!(changed, Err(RecvError::Closed))
    }

    pub(super) fn asked(&self) -> Option<Instant> {
        self.due.asked
    }

    pub(super) async fn sweep(&mut self, line: &Line<'_>) -> bool {
        let is_due = self.due.next();
        if self.held.is_empty() {
            return true;
        }
        if self.due.sweeps.is_multiple_of(KEEP_EVERY_SWEEPS) && !self.keep(line).await {
            return false;
        }
        !is_due || self.check(line).await
    }

    pub(super) async fn check(&mut self, line: &Line<'_>) -> bool {
        self.due.asked = None;
        let mut index = 0;
        while index < self.held.len() {
            let goes_on = match line.standing(&self.held[index]).await {
                Standing::Lost(reason) => {
                    let held = self.held.remove(index);
                    line.dismiss(held, reason).await
                }
                Standing::Writes(write) => {
                    let held = &mut self.held[index];
                    index += 1;
                    let is_news = std::mem::replace(&mut held.write, write) != write;
                    !is_news || line.rights(&held.room, write).await
                }
            };
            if !goes_on {
                return false;
            }
        }
        true
    }

    async fn keep(&self, line: &Line<'_>) -> bool {
        let is_asking = self.due.sweeps.is_multiple_of(ASK_EVERY_SWEEPS);
        for held in &self.held {
            if !line.keeps_alone(held).await && is_asking && !line.ask(&held.room).await {
                return false;
            }
        }
        if let Err(error) = line.rooms.expire().await {
            tracing::warn!(%error, "members of a lost connection could not be dropped");
        }
        true
    }

    pub(super) async fn end(&self, cloud: &Cloud) {
        if let Err(error) = cloud.live_rooms.drop_stream(&self.stream).await {
            tracing::warn!(%error, "the members of a closed stream stay until they expire");
        }
    }
}

fn decoded(data: &str) -> Option<String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()?;
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_stream_asks_rarely_and_a_change_is_looked_at_next() {
        let mut due = Due::default();
        let quiet = (0..30).filter(|_| due.next()).count();
        due.ask(Instant::now());
        let after_a_change = (due.next(), due.next());

        assert_eq!(quiet, 3);
        assert_eq!(after_a_change, (true, false));
    }
}
