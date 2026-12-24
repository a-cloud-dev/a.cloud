use std::{
    net::{IpAddr, Ipv6Addr},
    sync::Arc,
};

use tokio_rustls::rustls::ClientConfig;

use super::{Queued, Room, State};
use crate::service::{
    Failure, LookupKind, Route, Target, Trust,
    dial::dial,
    event::{Event, Findings, Opening},
    unproven,
};

const MAX_NAME_BYTES: usize = 253;
const FAILED: &str = "the lookup failed";

impl Room {
    pub(crate) fn connect(self: &Arc<Self>, target: Target, encrypted: Option<Trust>) -> u64 {
        let target = Arc::new(target);
        let nowhere = IpAddr::V6(Ipv6Addr::UNSPECIFIED);
        let place = self.shared.place(nowhere);
        let mut state = self.state();
        let is_full = state.is_closed
            || state.lines.len() >= self.limits.max_connections
            || state.outward() >= self.limits.max_outward;
        match place.filter(|_| !is_full) {
            Some(place) => {
                let seat = state.take_seat(nowhere, place, None);
                let line = seat.line;
                if let Some(found) = state.lines.get_mut(&line) {
                    found.target = Some(target.clone());
                }
                drop(state);
                tokio::spawn(dial(self.clone(), target, encrypted, seat));
                line
            }
            None => {
                state.last += 1;
                let line = state.last;
                drop(state);
                self.not_opened(line, Failure::Limit);
                line
            }
        }
    }

    pub(in crate::service) fn goes_to(&self, line: u64, address: IpAddr) -> bool {
        let mut state = self.state();
        let most = self.limits.max_outward_per_address;
        let counted = state.outward_per_network.clone().enter(address, most);
        let is_allowed = counted.is_some();
        if let Some(found) = state.lines.get_mut(&line) {
            found.address = address.to_canonical();
            found.counted = counted;
        }
        is_allowed
    }

    pub(in crate::service) fn opened(&self, line: u64, peer: IpAddr, is_secure: bool) {
        if let Some(found) = self.state().lines.get_mut(&line) {
            found.has_arrived = true;
            found.is_secure = is_secure;
        }
        self.push(Event::Opened(Opening {
            connection: line,
            peer: Ok(peer.to_canonical().to_string()),
        }));
    }

    pub(in crate::service) fn not_opened(&self, line: u64, failure: Failure) {
        self.left(line, String::new());
        self.push(Event::Opened(Opening {
            connection: line,
            peer: Err(failure),
        }));
    }

    pub(in crate::service) fn encryption(&self, trust: Trust) -> Result<Arc<ClientConfig>, String> {
        match trust {
            Trust::Any => unproven::config().map_err(|error| error.to_string()),
            Trust::Verified => self.host.trusted(),
        }
    }

    pub(in crate::service) async fn route(&self, target: Arc<Target>) -> Result<Route, Failure> {
        let host = self.host.clone();
        let asked = tokio::spawn(async move { host.route(&target).await });
        asked
            .await
            .unwrap_or_else(|_| Err(Failure::Unavailable(FAILED.to_owned())))
    }

    pub(crate) fn look_up(self: &Arc<Self>, kind: LookupKind, name: String) -> u64 {
        let (lookup, refusal) = {
            let mut state = self.state();
            state.last += 1;
            state.lookups += 1;
            let refusal = if state.lookups > self.limits.max_lookups {
                Some(Failure::Limit)
            } else if name.is_empty() || name.len() > MAX_NAME_BYTES {
                Some(Failure::Invalid)
            } else {
                None
            };
            (state.last, refusal)
        };
        if let Some(refusal) = refusal {
            self.found(lookup, Err(refusal));
            return lookup;
        }
        let room = self.clone();
        tokio::spawn(async move {
            let host = room.host.clone();
            let asking = tokio::spawn(async move { host.look_up(kind, &name).await });
            let stop = asking.abort_handle();
            let failed = |reason: &str| Err(Failure::Unavailable(reason.to_owned()));
            let answer = match tokio::time::timeout(room.limits.lookup, asking).await {
                Ok(answer) => answer.unwrap_or_else(|_| failed(FAILED)),
                Err(_) => {
                    stop.abort();
                    failed("the lookup took too long")
                }
            };
            room.found(lookup, answer);
        });
        lookup
    }

    fn found(&self, lookup: u64, answer: Result<Option<crate::service::Finding>, Failure>) {
        let mut state = self.state();
        if !state.is_closed {
            state.events.push_back(Queued {
                event: Event::Found(Findings { lookup, answer }),
                _permit: None,
            });
        }
        drop(state);
        self.wake.notify_one();
    }
}

impl State {
    fn outward(&self) -> usize {
        let is_outward = |line: &&super::Line| line.target.is_some();
        self.lines.values().filter(is_outward).count()
    }
}
