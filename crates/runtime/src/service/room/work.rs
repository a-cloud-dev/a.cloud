use std::{net::IpAddr, sync::Arc};

use super::{Room, Seat};
use crate::service::event::{Ending, Event};

const NOWHERE: IpAddr = IpAddr::V6(std::net::Ipv6Addr::UNSPECIFIED);
const MAX_WORKERS: usize = 64;

impl Room {
    pub(crate) fn attend(self: &Arc<Self>) -> u64 {
        let mut state = self.state();
        let workers = state.lines.values().filter(|line| line.is_worker).count();
        if state.is_closed || state.is_leaving || workers >= MAX_WORKERS {
            state.last += 1;
            let line = state.last;
            drop(state);
            self.push(Event::Closed(Ending {
                connection: line,
                reason: "no work begins now".to_owned(),
            }));
            return line;
        }
        let seat = state.take_seat(NOWHERE, None, None);
        let line = seat.line;
        if let Some(found) = state.lines.get_mut(&line) {
            found.is_worker = true;
            found.has_arrived = true;
        }
        drop(state);
        tokio::spawn(until_it_ends(self.clone(), seat));
        line
    }

    pub(crate) fn trouble(&self, worker: String, text: Option<String>) {
        let mut state = self.state();
        let Some(text) = text else {
            state.troubles.remove(&worker);
            return;
        };
        if state.troubles.contains_key(&worker) || state.troubles.len() < MAX_WORKERS {
            state.troubles.insert(worker, text);
        }
    }

    pub(in crate::service) fn troubles(&self) -> Vec<(String, String)> {
        let state = self.state();
        let found = state.troubles.iter();
        found
            .map(|(name, text)| (name.clone(), text.clone()))
            .collect()
    }
}

async fn until_it_ends(room: Arc<Room>, mut seat: Seat) {
    tokio::select! {
        () = seat.cut.cancelled() => {}
        _order = seat.orders.recv() => {}
    }
    room.left(seat.line, String::new());
}
