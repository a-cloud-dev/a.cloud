use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use blake3::Hash;

use super::locked;
use crate::{error::Error, shape::incompatible};

const LONGER_EACH_TIME: [u32; 2] = [1, 6];
const TOO_OFTEN_OUT_OF_MEMORY: u32 = 3;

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
pub(super) struct Refused {
    packages: Mutex<HashMap<Hash, Refusal>>,
    out_of_memory: Mutex<HashMap<Hash, u32>>,
}

impl Refused {
    pub(super) fn remember(&self, package: Hash, reason: String, first_pause: Duration) {
        let mut refused = locked(&self.packages);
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

    pub(super) fn is_too_large(&self, package: Hash) -> bool {
        let mut ended = locked(&self.out_of_memory);
        let times = ended.entry(package).or_default();
        *times += 1;
        *times >= TOO_OFTEN_OUT_OF_MEMORY
    }

    pub(super) fn ran_out_of_memory(&self, package: &Hash) -> bool {
        locked(&self.out_of_memory).contains_key(package)
    }

    pub(super) fn forget(&self, package: &Hash) {
        locked(&self.packages).remove(package);
        locked(&self.out_of_memory).remove(package);
    }

    pub(super) fn newly_over(&self) -> u64 {
        let mut found = 0;
        for refusal in locked(&self.packages).values_mut() {
            if refusal.is_over() && !refusal.is_told {
                refusal.is_told = true;
                found += 1;
            }
        }
        found
    }

    pub(super) fn require_absent(&self, package: &Hash) -> Result<(), Error> {
        match locked(&self.packages)
            .get(package)
            .filter(|refusal| !refusal.is_over())
        {
            Some(refusal) => Err(incompatible(refusal.reason.clone())),
            None => Ok(()),
        }
    }
}
