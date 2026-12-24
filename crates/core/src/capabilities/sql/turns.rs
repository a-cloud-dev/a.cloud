use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::Instant;

use super::locked;
use crate::capabilities::{CapabilityError, CapabilityResult};

#[derive(Clone)]
pub(super) struct Queue {
    places: Arc<Semaphore>,
    moved: Arc<Mutex<Instant>>,
}

pub(super) struct Place {
    _permit: OwnedSemaphorePermit,
    moved: Arc<Mutex<Instant>>,
}

impl Drop for Place {
    fn drop(&mut self) {
        *locked(&self.moved) = Instant::now();
    }
}

impl Queue {
    pub(super) fn of(places: usize) -> Self {
        Self {
            places: Arc::new(Semaphore::new(places)),
            moved: Arc::new(Mutex::new(Instant::now())),
        }
    }

    pub(super) async fn enter(&self, patience: Duration) -> CapabilityResult<Place> {
        tokio::select! {
            biased;
            entered = self.places.clone().acquire_owned() => Ok(Place {
                _permit: entered.map_err(|_| CapabilityError::Unavailable)?,
                moved: self.moved.clone(),
            }),
            () = self.stands_still_for(patience) => Err(none_free()),
        }
    }

    async fn stands_still_for(&self, patience: Duration) {
        let asked = Instant::now();
        loop {
            let until = asked.max(*locked(&self.moved)) + patience;
            if until <= Instant::now() {
                return;
            }
            tokio::time::sleep_until(until).await;
        }
    }
}

pub(super) fn none_free() -> CapabilityError {
    CapabilityError::Limit("no database connection is free".into())
}
