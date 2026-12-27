use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use blake3::Hash;

use super::locked;
use crate::{error::Error, shape::incompatible};

const LONGER_EACH_TIME: [u32; 2] = [1, 6];

struct Refusal {
    reason: String,
    times: usize,
    until: Option<Instant>,
    is_told: bool,
}

impl Refusal {
    fn is_over(&self) -> bool {
        self.until.is_some_and(|until| until <= Instant::now())
    }
}

#[derive(Default)]
pub(super) struct Refused(Mutex<HashMap<Hash, Refusal>>);

impl Refused {
    pub(super) fn remember(&self, package: Hash, reason: String, first_pause: Duration) {
        let mut refused = locked(&self.0);
        let earlier = refused.get(&package).map_or(0, |refusal| refusal.times);
        let refusal = Refusal {
            reason,
            times: earlier + 1,
            until: LONGER_EACH_TIME
                .get(earlier)
                .map(|times| Instant::now() + first_pause * *times),
            is_told: false,
        };
        refused.insert(package, refusal);
    }

    pub(super) fn forget(&self, package: &Hash) {
        locked(&self.0).remove(package);
    }

    pub(super) fn newly_over(&self) -> u64 {
        let mut found = 0;
        for refusal in locked(&self.0).values_mut() {
            if refusal.is_over() && !refusal.is_told {
                refusal.is_told = true;
                found += 1;
            }
        }
        found
    }

    pub(super) fn require_absent(&self, package: &Hash) -> Result<(), Error> {
        match locked(&self.0)
            .get(package)
            .filter(|refusal| !refusal.is_over())
        {
            Some(refusal) => Err(incompatible(refusal.reason.clone())),
            None => Ok(()),
        }
    }
}
