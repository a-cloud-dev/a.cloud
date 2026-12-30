use std::{
    collections::{BTreeSet, VecDeque},
    net::IpAddr,
};

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{Line, ORDERS_PER_LINE, Room, Seat, State};
use crate::service::{
    limits::{ServiceLimits, share_of},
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
        let most = share_of(
            &self.limits.servers,
            self.limits.max_unidentified_per_address,
        );
        let stranger = self.shared.strangers.enter(address, most)?;
        Some(state.take_seat(address, Some(place), Some(stranger)))
    }

    pub(crate) fn identified(&self, line: u64) {
        let mut state = self.state();
        let State { lines, known, .. } = &mut *state;
        if let Some(found) = lines.get_mut(&line) {
            found.is_introduced = true;
            if known.contains(&found.address) {
                found.stranger = None;
            }
        }
    }

    pub(in crate::service) async fn stays_unknown(&self, line: u64) {
        tokio::time::sleep(self.limits.introduction).await;
        let is_known = {
            let state = self.state();
            let found = state.lines.get(&line);
            found.is_some_and(|line| line.is_introduced)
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
        if let Some(found) = self.lines.get(&line) {
            keep_the_newest(&mut self.known, found.address, most);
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
                is_introduced: false,
                target: None,
                counted: None,
                of_share: None,
                is_worker: false,
                is_unwelcome: false,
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

fn keep_the_newest(known: &mut VecDeque<IpAddr>, address: IpAddr, most: usize) {
    known.retain(|one| *one != address);
    known.push_back(address);
    if known.len() > most {
        known.pop_front();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_seen_longest_ago_is_forgotten_first() {
        let [first, second, third]: [IpAddr; 3] =
            ["192.0.2.1", "192.0.2.2", "192.0.2.3"].map(|text| text.parse().unwrap());
        let mut known = VecDeque::new();
        for address in [first, second, first, third] {
            keep_the_newest(&mut known, address, 2);
        }
        assert_eq!(known, [first, third]);
    }
}
