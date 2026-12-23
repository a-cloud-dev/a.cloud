use std::sync::Arc;

use acloud_core::capabilities::RoomNotice;
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::Instant;

use super::rooms::{Line, Notices, Rooms};
use super::until;

pub(super) type Changes = broadcast::Receiver<()>;

pub(super) enum Heard {
    Notice(Result<Option<Arc<RoomNotice>>, RecvError>),
    Changed(Result<(), RecvError>),
    Due,
}

pub(super) struct Feed {
    pub(super) notices: Notices,
    pub(super) rights: Changes,
}

impl Feed {
    pub(super) async fn next(&mut self, asked: Option<Instant>) -> Heard {
        tokio::select! {
            notice = self.notices.recv() => Heard::Notice(notice),
            changed = self.rights.recv() => Heard::Changed(changed),
            () = until(asked) => Heard::Due,
        }
    }
}

impl Rooms {
    pub(super) async fn take_in(&mut self, line: &Line<'_>, heard: Heard) -> bool {
        match heard {
            Heard::Notice(notice) => self.receive(line, notice).await,
            Heard::Changed(changed) => self.ask(changed, super::SETTLING),
            Heard::Due => self.check(line).await,
        }
    }
}
