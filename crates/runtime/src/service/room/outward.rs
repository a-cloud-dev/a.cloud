use std::{
    net::{IpAddr, Ipv6Addr},
    sync::Arc,
};

use tokio::sync::OwnedSemaphorePermit;
use tokio_rustls::rustls::ClientConfig;
use tokio_util::task::AbortOnDropHandle;

use super::{Queued, Room};
use crate::service::{
    Failure, Finding, LookupKind, Route, Target, Trust,
    dial::dial,
    event::{Event, Findings, Opening},
    unproven,
};

const FAILED: &str = "the lookup failed";

impl Room {
    pub(crate) fn connect(self: &Arc<Self>, target: Target, encrypted: Option<Trust>) -> u64 {
        let target = Arc::new(target);
        let nowhere = IpAddr::V6(Ipv6Addr::UNSPECIFIED);
        let of_share = self.share.connection();
        let places = of_share.and_then(|share| Some((share, self.shared.place(nowhere)?)));
        let mut state = self.state();
        let is_full = state.is_closed || state.lines.len() >= self.limits.max_connections;
        match places.filter(|_| !is_full) {
            Some((of_share, place)) => {
                let seat = state.take_seat(nowhere, Some(place), None);
                let line = seat.line;
                if let Some(found) = state.lines.get_mut(&line) {
                    found.target = Some(target.clone());
                    found.of_share = Some(of_share);
                }
                drop(state);
                tokio::spawn(dial(self.clone(), target, encrypted, seat));
                line
            }
            None => {
                drop(state);
                self.connect_refused(Failure::Limit)
            }
        }
    }

    fn next_number(&self) -> u64 {
        let mut state = self.state();
        state.last += 1;
        state.last
    }

    pub(crate) fn connect_refused(&self, failure: Failure) -> u64 {
        let line = self.next_number();
        self.not_opened(line, failure);
        line
    }

    pub(crate) fn look_up_refused(&self, failure: Failure) -> u64 {
        let lookup = self.next_number();
        self.found(lookup, Err(failure), None);
        lookup
    }

    pub(in crate::service) fn goes_to(&self, line: u64, address: IpAddr) -> bool {
        let counted = self.share.target(address);
        let mut state = self.state();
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
        AbortOnDropHandle::new(asked)
            .await
            .unwrap_or_else(|_| Err(Failure::Unavailable(FAILED.to_owned())))
    }

    pub(crate) fn look_up(self: &Arc<Self>, kind: LookupKind, name: String) -> u64 {
        let Some(place) = self.share.lookup() else {
            return self.look_up_refused(Failure::Limit);
        };
        let lookup = self.next_number();
        let room = self.clone();
        tokio::spawn(async move {
            let host = room.host.clone();
            let asking = tokio::spawn(async move { host.look_up(kind, &name).await });
            let asking = AbortOnDropHandle::new(asking);
            let failed = |reason: &str| Err(Failure::Unavailable(reason.to_owned()));
            let answer = match tokio::time::timeout(room.limits.lookup, asking).await {
                Ok(answer) => answer.unwrap_or_else(|_| failed(FAILED)),
                Err(_) => failed("the lookup took too long"),
            };
            room.found(lookup, answer, Some(place));
        });
        lookup
    }

    fn found(
        &self,
        lookup: u64,
        answer: Result<Option<Finding>, Failure>,
        place: Option<OwnedSemaphorePermit>,
    ) {
        let mut state = self.state();
        if !state.is_closed {
            state.events.push_back(Queued {
                event: Event::Found(Findings { lookup, answer }),
                _permit: place,
            });
        }
        drop(state);
        self.wake.notify_one();
    }
}
