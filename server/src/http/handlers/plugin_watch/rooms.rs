use std::sync::Arc;
use std::time::Duration;

use acloud_api::{LiveClosed, LiveMessage, LiveSnapshot};
use acloud_core::capabilities::RoomStanding;
use acloud_platform::{LiveRooms, Room, RoomEvent, RoomNotice};
use laravel::http::sse::{Event, Sender};
use laravel::prelude::*;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, mpsc};
use tokio::time::timeout;

use super::line::{Held, Line, Seated, closed, reference, views, while_held};
use crate::services::component_runtime::{Decided, Place, StreamPlace};

const ASK_EVERY_SWEEPS: u32 = 2;
const FAREWELL: Duration = Duration::from_millis(250);

pub(super) type Notices = broadcast::Receiver<Option<Arc<RoomNotice>>>;
pub(super) type Verdicts = mpsc::UnboundedReceiver<Decided>;

pub(super) struct Rooms {
    pub(super) stream: String,
    held: Vec<Held>,
    sweeps: u32,
    place: StreamPlace,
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
        match &notice.event {
            RoomEvent::Joined {
                member,
                stream,
                after,
            } => {
                let is_here = *stream == self.stream;
                return !is_here || self.admit(line, &notice.room, member, *after).await;
            }
            RoomEvent::Left { member } if self.of(member).is_some() => {
                return self.let_go(line, member).await;
            }
            _ => {}
        }
        let Some(index) = self.held.iter().position(|held| held.room == notice.room) else {
            return true;
        };
        let over = self.held[index].place.over.clone();
        match &notice.event {
            RoomEvent::Ops { .. } => line.news(&mut self.held[index]).await,
            RoomEvent::Presence | RoomEvent::Left { .. } => {
                while_held(&over, line.presence(&notice.room)).await
            }
            RoomEvent::Signal { from, data } => {
                while_held(&over, line.signal(&self.held[index], (from, data))).await
            }
            RoomEvent::Reverted => {
                let held = self.held.remove(index);
                line.close(&held, LiveClosed::Reverted).await
            }
            RoomEvent::Seeded => {
                let member = self.held[index].member.clone();
                self.admit(line, &notice.room, &member, None).await
            }
            RoomEvent::Joined { .. } => true,
        }
    }

    fn of(&self, member: &str) -> Option<usize> {
        self.held.iter().position(|held| held.member == member)
    }

    async fn let_go(&mut self, line: &Line<'_>, member: &str) -> bool {
        let Some(index) = self.of(member) else {
            return true;
        };
        let room = self.held.remove(index).room;
        line.ask(&room).await
    }

    fn kept_place(&mut self, room: &Room, member: &str) -> Option<Place> {
        let index = self.held.iter().position(|held| held.room == *room)?;
        let before = self.held.remove(index);
        (before.member == member).then_some(before.place)
    }

    async fn admit(
        &mut self,
        line: &Line<'_>,
        room: &Room,
        member: &str,
        after: Option<i64>,
    ) -> bool {
        let Ok(found) = line.rooms.member(member).await else {
            return false;
        };
        let Some(held) = found else {
            return true;
        };
        if held.person != line.person() || held.room != *room {
            return true;
        }
        let Ok(access) = line.access(room).await else {
            return false;
        };
        let Some((flight, allowed)) = access else {
            return true;
        };
        let write = allowed.rights.write;
        let told = RoomStanding {
            version: held.digest.clone(),
            ..allowed
        };
        let seat = self
            .kept_place(room, member)
            .or_else(|| flight.hold_room(&self.place, (member, room), told));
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
        let Some(index) = self.of(&verdict.member) else {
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

    async fn keep(&mut self, line: &Line<'_>) -> bool {
        let is_asking = self.sweeps.is_multiple_of(ASK_EVERY_SWEEPS);
        let mut gone = Vec::new();
        for held in &self.held {
            match line.seated(held).await {
                Seated::Gone => gone.push(held.member.clone()),
                Seated::Unknown if is_asking && !line.ask(&held.room).await => return false,
                Seated::Kept | Seated::Unknown => {}
            }
        }
        if !self.let_all_go(line, &gone).await {
            return false;
        }
        if let Err(error) = line.rooms.expire().await {
            tracing::warn!(%error, "members of a lost connection could not be dropped");
        }
        true
    }

    async fn let_all_go(&mut self, line: &Line<'_>, gone: &[String]) -> bool {
        for member in gone {
            if !self.let_go(line, member).await {
                return false;
            }
        }
        true
    }

    pub(super) fn is_refused(&self) -> bool {
        self.place.is_refused()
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

    pub(super) async fn end(&self, rooms: &LiveRooms) {
        if let Err(error) = rooms.drop_stream(&self.stream).await {
            tracing::warn!(%error, "the members of a closed stream stay until they expire");
        }
    }
}
