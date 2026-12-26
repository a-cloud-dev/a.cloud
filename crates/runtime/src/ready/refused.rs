use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use blake3::Hash;

use super::locked;
use crate::{error::Error, shape::incompatible};

const REMEMBERED_FOR: Duration = Duration::from_mins(10);

#[derive(Default)]
pub(super) struct Refused(Mutex<HashMap<Hash, (Instant, String)>>);

impl Refused {
    pub(super) fn remember(&self, package: Hash, reason: String) {
        locked(&self.0).insert(package, (Instant::now(), reason));
    }

    pub(super) fn require_absent(&self, package: &Hash) -> Result<(), Error> {
        let mut refused = locked(&self.0);
        refused.retain(|_, (since, _)| since.elapsed() < REMEMBERED_FOR);
        match refused.get(package) {
            Some((_, reason)) => Err(incompatible(reason.clone())),
            None => Ok(()),
        }
    }
}
