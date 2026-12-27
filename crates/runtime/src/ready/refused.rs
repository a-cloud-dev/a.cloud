use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use blake3::Hash;

use super::locked;
use crate::{error::Error, shape::incompatible};

struct Refusal {
    reason: String,
    until: Option<Instant>,
}

impl Refusal {
    fn holds(&self) -> bool {
        self.until.is_none_or(|until| Instant::now() < until)
    }
}

#[derive(Default)]
pub(super) struct Refused(Mutex<HashMap<Hash, Refusal>>);

impl Refused {
    pub(super) fn remember(&self, package: Hash, reason: String, time: Duration) {
        self.add(package, reason, Some(Instant::now() + time));
    }

    pub(super) fn remember_for_good(&self, package: Hash, reason: &str) {
        self.add(package, reason.to_owned(), None);
    }

    pub(super) fn try_again(&self, package: &Hash) {
        locked(&self.0).retain(|known, refusal| known != package || refusal.until.is_some());
    }

    pub(super) fn forget_old(&self) -> u64 {
        let mut refused = locked(&self.0);
        let before = refused.len();
        refused.retain(|_, refusal| refusal.holds());
        (before - refused.len()) as u64
    }

    pub(super) fn require_absent(&self, package: &Hash) -> Result<(), Error> {
        match locked(&self.0)
            .get(package)
            .filter(|refusal| refusal.holds())
        {
            Some(refusal) => Err(incompatible(refusal.reason.clone())),
            None => Ok(()),
        }
    }

    fn add(&self, package: Hash, reason: String, until: Option<Instant>) {
        locked(&self.0).insert(package, Refusal { reason, until });
    }
}
