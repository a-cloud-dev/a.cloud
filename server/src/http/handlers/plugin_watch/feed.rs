use std::sync::Arc;

use acloud_core::capabilities::RoomNotice;
use tokio::sync::broadcast::error::RecvError;

use super::line::Line;
use super::rooms::{Notices, Rooms, Verdicts};
use crate::services::component_runtime::Decided;

pub(super) enum Heard {
    Notice(Result<Option<Arc<RoomNotice>>, RecvError>),
    Verdict(Decided),
}

pub(super) struct Feed {
    pub(super) notices: Notices,
    pub(super) verdicts: Verdicts,
}

impl Feed {
    pub(super) async fn next(&mut self) -> Heard {
        tokio::select! {
            biased;
            Some(verdict) = self.verdicts.recv() => Heard::Verdict(verdict),
            notice = self.notices.recv() => Heard::Notice(notice),
        }
    }
}

impl Rooms {
    pub(super) async fn take_in(&mut self, line: &Line<'_>, heard: Heard) -> bool {
        match heard {
            Heard::Notice(notice) => self.receive(line, notice).await,
            Heard::Verdict(verdict) => self.follow(line, verdict).await,
        }
    }
}
