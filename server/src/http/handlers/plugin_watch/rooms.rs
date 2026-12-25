use std::sync::Arc;
use std::time::Duration;

use acloud_api::{LiveClosed, LiveMemberView, LiveMessage, LiveOpView, LiveRoomRef, LiveSnapshot};
use acloud_core::Cloud;
use acloud_core::capabilities::{LiveOp, LiveRooms, Room, RoomEvent, RoomNotice, RoomStanding};
use acloud_runtime::{Caller, Identity};
use laravel::http::sse::{Event, Sender};
use laravel::prelude::*;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, mpsc};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use crate::services::component_runtime::{ComponentRuntime, Decided, Flight, Place, StreamPlace};

const ASK_EVERY_SWEEPS: u32 = 2;
const SENT_WITHIN: Duration = Duration::from_secs(10);
const FAREWELL: Duration = Duration::from_millis(250);

pub(super) type Notices = broadcast::Receiver<Option<Arc<RoomNotice>>>;
pub(super) type Verdicts = mpsc::UnboundedReceiver<Decided>;

struct Held {
    room: Room,
    member: String,
    digest: String,
    seen: i64,
    write: bool,
    place: Place,
}

pub(super) struct Rooms {
    pub(super) stream: String,
    held: Vec<Held>,
    sweeps: u32,
    place: StreamPlace,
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

fn closed(room: &Room, reason: LiveClosed) -> LiveMessage {
    let room = reference(room);
    LiveMessage::Closed { room, reason }
}

async fn while_held(over: &CancellationToken, work: impl Future<Output = bool>) -> bool {
    tokio::select! {
        biased;
        () = over.cancelled() => true,
        goes_on = work => goes_on,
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
        let sent = self.sender.send(Event::message(Json(message)));
        matches!(timeout(SENT_WITHIN, sent).await, Ok(Ok(())))
    }

    async fn access(&self, room: &Room) -> Option<(Flight, RoomStanding)> {
        let flight = self.runtime.flight().await.ok()?;
        let (version, rights) = flight
            .room_access(self.plugin, self.caller, (&room.kind, &room.id))
            .await
            .ok()
            .filter(|(_, rights)| rights.read)?;
        Some((flight, RoomStanding { version, rights }))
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

    async fn news(&self, held: &mut Held) -> bool {
        let over = held.place.over.clone();
        while_held(&over, self.newer(held)).await
    }

    async fn dismiss(&self, mut held: Held, reason: LiveClosed) -> bool {
        if reason == LiveClosed::Updated && !self.news(&mut held).await {
            return false;
        }
        self.close(&held, reason).await
    }

    async fn close(&self, held: &Held, reason: LiveClosed) -> bool {
        self.part(&held.room, &held.member, reason).await
    }

    async fn refuse(&self, room: &Room, member: &str) -> bool {
        self.part(room, member, LiveClosed::Full).await
    }

    async fn part(&self, room: &Room, member: &str, reason: LiveClosed) -> bool {
        if let Err(error) = self.rooms.leave(member, self.person()).await {
            tracing::warn!(%error, "a member could not leave");
        }
        self.send(closed(room, reason)).await
    }
}

impl Rooms {
    pub(super) fn new(stream: String, place: StreamPlace) -> Self {
        Self {
            stream,
            held: Vec::new(),
            sweeps: 0,
            place,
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
        let over = self.held[index].place.over.clone();
        match &notice.event {
            RoomEvent::Ops { .. } => line.news(&mut self.held[index]).await,
            RoomEvent::Presence => while_held(&over, line.presence(&notice.room)).await,
            RoomEvent::Signal { from, data } if *from != self.held[index].member => {
                let room = reference(&notice.room);
                let from = from.clone();
                match decoded(data) {
                    Some(data) => {
                        let signal = LiveMessage::Signal { room, from, data };
                        while_held(&over, line.send(signal)).await
                    }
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
        let Some((flight, allowed)) = line.access(room).await else {
            return true;
        };
        let write = allowed.rights.write;
        let told = RoomStanding {
            version: held.digest.clone(),
            ..allowed
        };
        let seat = flight.hold_room(&self.place, (member, room), told);
        drop(flight);
        let Some(place) = seat else {
            return line.refuse(room, member).await;
        };
        let over = place.over.clone();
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
            write,
            place,
        });
        let joined = LiveMessage::Joined {
            room: reference(room),
            member: member.to_owned(),
            version: backlog.version,
            write,
            snapshot: backlog
                .snapshot
                .map(|(version, data)| LiveSnapshot { version, data }),
            ops: views(backlog.ops),
        };
        let greeting = async { line.send(joined).await && line.presence(room).await };
        while_held(&over, greeting).await
    }

    async fn resync(&mut self, line: &Line<'_>) -> bool {
        for held in &mut self.held {
            let over = held.place.over.clone();
            let news = async { line.newer(held).await && line.presence(&held.room).await };
            if !while_held(&over, news).await {
                return false;
            }
        }
        true
    }

    pub(super) async fn follow(&mut self, line: &Line<'_>, verdict: Decided) -> bool {
        let Some(index) = self
            .held
            .iter()
            .position(|held| held.member == verdict.member)
        else {
            return true;
        };
        let reason = match verdict.standing {
            None => LiveClosed::Revoked,
            Some(now) if now.version != self.held[index].digest => LiveClosed::Updated,
            Some(now) => {
                let held = &mut self.held[index];
                let is_news = std::mem::replace(&mut held.write, now.rights.write) != held.write;
                return !is_news || line.rights(&held.room, now.rights.write).await;
            }
        };
        let held = self.held.remove(index);
        line.dismiss(held, reason).await
    }

    pub(super) async fn sweep(&mut self, line: &Line<'_>) -> bool {
        self.sweeps = self.sweeps.wrapping_add(1);
        self.held.is_empty() || self.keep(line).await
    }

    async fn keep(&self, line: &Line<'_>) -> bool {
        let is_asking = self.sweeps.is_multiple_of(ASK_EVERY_SWEEPS);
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

    pub(super) async fn withdraw(&self, sender: &Sender) {
        let farewell = async {
            for held in &self.held {
                let message = closed(&held.room, LiveClosed::Revoked);
                if sender.send(Event::message(Json(message))).await.is_err() {
                    return;
                }
            }
        };
        if timeout(FAREWELL, farewell).await.is_err() {
            tracing::debug!("a withdrawn stream ends without a word, its client does not read");
        }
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
