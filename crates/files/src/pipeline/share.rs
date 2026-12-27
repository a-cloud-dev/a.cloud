use std::collections::HashMap;
use std::hash::Hash;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::{BUDGET, BUDGET_UNITS, UNIT_BYTES, units};

const SHARE_UNITS: u32 = BUDGET_UNITS / 8;

#[derive(Clone, Debug)]
pub struct ReadShare(Arc<Semaphore>);

pub(super) struct Permits {
    _all: OwnedSemaphorePermit,
    _own: Option<OwnedSemaphorePermit>,
    _part: Option<Part>,
}

impl Permits {
    pub(super) fn counted_in(self, held: &Held, size: usize) -> Self {
        let units = units(size);
        held.0.fetch_add(units, Ordering::Relaxed);
        Self {
            _part: Some(Part {
                held: held.clone(),
                units,
            }),
            ..self
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Held(Arc<AtomicU32>);

impl Held {
    pub(super) fn leaves_room(&self, size: usize) -> bool {
        self.0.load(Ordering::Relaxed) + units(size) <= SHARE_UNITS
    }
}

struct Part {
    held: Held,
    units: u32,
}

impl Drop for Part {
    fn drop(&mut self) {
        self.held.0.fetch_sub(self.units, Ordering::Relaxed);
    }
}

impl Default for ReadShare {
    fn default() -> Self {
        Self(Arc::new(Semaphore::new(SHARE_UNITS as usize)))
    }
}

impl ReadShare {
    pub(super) fn fitting(&self, size: usize) -> usize {
        if self.0.available_permits() * 2 >= SHARE_UNITS as usize {
            size
        } else {
            size.min(UNIT_BYTES)
        }
    }
}

pub(super) async fn permits(share: Option<&ReadShare>, size: usize) -> Option<Permits> {
    let own = match share {
        Some(ReadShare(own)) => Some(Arc::clone(own).acquire_many_owned(units(size)).await.ok()?),
        None => None,
    };
    let all = Arc::clone(&BUDGET).acquire_many_owned(units(size)).await;
    Some(Permits {
        _all: all.ok()?,
        _own: own,
        _part: None,
    })
}

#[derive(Debug)]
pub struct ReadShares<K>(Mutex<HashMap<K, Weak<Semaphore>>>);

impl<K> Default for ReadShares<K> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<K: Eq + Hash> ReadShares<K> {
    pub fn of(&self, reader: K) -> ReadShare {
        let mut shares = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = shares.get(&reader).and_then(Weak::upgrade) {
            return ReadShare(known);
        }
        shares.retain(|_, share| share.strong_count() > 0);
        let share = ReadShare::default();
        shares.insert(reader, Arc::downgrade(&share.0));
        share
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::TryAcquireError;

    use super::*;

    #[test]
    fn a_share_lasts_as_long_as_somebody_holds_a_part_of_it() -> Result<(), TryAcquireError> {
        let shares = ReadShares::default();
        let share = shares.of("anna");
        let part = Arc::clone(&share.0).try_acquire_many_owned(SHARE_UNITS)?;
        drop(share);

        assert_eq!(shares.of("anna").0.available_permits(), 0);
        assert_eq!(shares.of("ben").0.available_permits(), SHARE_UNITS as usize);
        drop(part);
        assert_eq!(
            shares.of("anna").0.available_permits(),
            SHARE_UNITS as usize
        );
        Ok(())
    }

    #[test]
    fn pieces_become_small_when_half_of_a_share_is_out() -> Result<(), TryAcquireError> {
        let share = ReadShare::default();
        let large = 8 * UNIT_BYTES;
        assert_eq!(share.fitting(large), large);

        let _out = Arc::clone(&share.0).try_acquire_many_owned(SHARE_UNITS / 2 + 1)?;

        assert_eq!(share.fitting(large), UNIT_BYTES);
        Ok(())
    }
}
