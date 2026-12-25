use std::{collections::BTreeSet, net::IpAddr};

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{Line, ORDERS_PER_LINE, Room, Seat, State};
use crate::service::{
    limits::ServiceLimits,
    shared::{Counted, Place},
};

impl Room {
    pub(in crate::service) fn seat(&self, address: IpAddr) -> Option<Seat> {
        let mut state = self.state();
        if state.is_closed
            || state.is_leaving
            || state.events.len() >= self.limits.max_events_waiting / 2
            || !state.has_a_place_for(address.to_canonical(), &self.limits)
        {
            return None;
        }
        let place = self.shared.place(address)?;
        let most = self.limits.max_unidentified_per_address;
        let stranger = self.shared.strangers.enter(address, most)?;
        Some(state.take_seat(address, Some(place), Some(stranger)))
    }

    pub(crate) fn identified(&self, line: u64) {
        if let Some(found) = self.state().lines.get_mut(&line) {
            found.stranger = None;
        }
    }

    pub(in crate::service) async fn stays_unknown(&self, line: u64) {
        tokio::time::sleep(self.limits.introduction).await;
        let is_known = {
            let state = self.state();
            let found = state.lines.get(&line);
            found.is_some_and(|line| line.stranger.is_none())
        };
        if is_known {
            std::future::pending::<()>().await;
        }
    }
}

impl State {
    fn has_a_place_for(&self, address: IpAddr, limits: &ServiceLimits) -> bool {
        if self.lines.len() >= limits.max_connections {
            return false;
        }
        let for_strangers = limits.max_connections - limits.max_connections / 4;
        let strangers = self.lines.values().filter(|line| line.stranger.is_some());
        strangers.count() < for_strangers || self.known.contains(&address)
    }

    pub(super) fn remember(&mut self, line: u64, most: usize) {
        let address = self.lines.get(&line).map(|found| found.address);
        if let Some(address) = address.filter(|_| self.known.len() < most) {
            self.known.insert(address);
        }
    }

    pub(super) fn take_seat(
        &mut self,
        address: IpAddr,
        place: Option<Place>,
        stranger: Option<Counted>,
    ) -> Seat {
        self.last += 1;
        let line = self.last;
        let (sender, orders) = mpsc::channel(ORDERS_PER_LINE);
        let cut = CancellationToken::new();
        self.lines.insert(
            line,
            Line {
                orders: sender,
                cut: cut.clone(),
                address: address.to_canonical(),
                place,
                person: None,
                stranger,
                target: None,
                counted: None,
                of_share: None,
                is_worker: false,
                is_secure: false,
                is_signing_in: false,
                has_arrived: false,
                is_switching: false,
                waiting_out: 0,
                news: 0,
                has_missed: false,
                has_unread_sent: false,
                names: BTreeSet::new(),
            },
        );
        Seat { line, orders, cut }
    }
}
