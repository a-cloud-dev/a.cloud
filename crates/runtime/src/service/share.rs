use std::{
    net::IpAddr,
    sync::{Arc, Mutex, PoisonError, atomic::AtomicUsize},
    time::Duration,
};

use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore},
    time::Instant,
};

use super::{
    limits::{ServiceLimits, share_of},
    paced::Budget,
    shared::{Counted, PerNetwork},
};

#[derive(Clone, Copy, Debug)]
pub struct Pace {
    pub at_once: u32,
    pub gap: Duration,
}

struct Paced {
    pace: Pace,
    next: Mutex<Instant>,
}

impl Paced {
    fn new(pace: Pace) -> Self {
        Self {
            pace,
            next: Mutex::new(Instant::now()),
        }
    }

    fn takes_one(&self) -> bool {
        let now = Instant::now();
        let ahead = self.pace.gap * self.pace.at_once.saturating_sub(1);
        let mut next = self.next.lock().unwrap_or_else(PoisonError::into_inner);
        let turn = (*next).max(now);
        if turn > now + ahead {
            return false;
        }
        *next = turn + self.pace.gap;
        true
    }
}

pub(super) struct Share {
    outward: Arc<Semaphore>,
    outward_per_network: Arc<PerNetwork>,
    max_per_network: usize,
    servers: Arc<AtomicUsize>,
    lookups: Arc<Semaphore>,
    connects_paced: Paced,
    lookups_paced: Paced,
    pub(super) computing: Arc<Budget>,
}

impl Share {
    pub(super) fn new(limits: &ServiceLimits) -> Arc<Self> {
        Arc::new(Self {
            outward: Arc::new(Semaphore::new(limits.max_outward)),
            outward_per_network: Arc::default(),
            max_per_network: limits.max_outward_per_address,
            servers: Arc::clone(&limits.servers),
            lookups: Arc::new(Semaphore::new(limits.max_lookups)),
            connects_paced: Paced::new(limits.connects),
            lookups_paced: Paced::new(limits.lookups),
            computing: Budget::new(limits.computing, limits.computing_span),
        })
    }

    pub(super) fn connection(&self) -> Option<OwnedSemaphorePermit> {
        let place = self.outward.clone().try_acquire_owned().ok()?;
        self.connects_paced.takes_one().then_some(place)
    }

    pub(super) fn target(&self, address: IpAddr) -> Option<Counted> {
        let most = share_of(&self.servers, self.max_per_network);
        self.outward_per_network.enter(address, most)
    }

    pub(super) fn lookup(&self) -> Option<OwnedSemaphorePermit> {
        let place = self.lookups.clone().try_acquire_owned().ok()?;
        self.lookups_paced.takes_one().then_some(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_burst_is_taken_and_then_one_after_each_gap() {
        let paced = Paced::new(Pace {
            at_once: 3,
            gap: Duration::from_secs(1),
        });
        let taken = || (0..9).filter(|_| paced.takes_one()).count();
        assert_eq!(taken(), 3);

        tokio::time::advance(Duration::from_millis(900)).await;
        assert_eq!(taken(), 0);
        tokio::time::advance(Duration::from_millis(1_100)).await;
        assert_eq!(taken(), 2);
        tokio::time::advance(Duration::from_secs(60)).await;
        assert_eq!(taken(), 3);
    }
}
