use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use acloud_core::capabilities::CapabilityError;

pub(super) const MAX_PENDING_FILES: i64 = 40;
pub(super) const MAX_PENDING_BYTES: i64 = 512 * 1024 * 1024;

pub(super) type Owner = (String, String, i64);

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Held {
    pub(super) files: i64,
    pub(super) bytes: i64,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Reservations(Arc<Mutex<HashMap<Owner, Held>>>);

#[derive(Debug)]
pub(super) struct Reservation {
    all: Reservations,
    owner: Owner,
    stored: Held,
    bytes: i64,
}

pub(super) fn waiting_is_full() -> CapabilityError {
    CapabilityError::Limit("too many files wait to be used".into())
}

impl Reservations {
    fn held(&self) -> MutexGuard<'_, HashMap<Owner, Held>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn take(&self, owner: Owner, stored: Held) -> Result<Reservation, CapabilityError> {
        let mut held = self.held();
        let reserved = held.get(&owner).copied().unwrap_or_default();
        if stored.files + reserved.files >= MAX_PENDING_FILES
            || stored.bytes + reserved.bytes >= MAX_PENDING_BYTES
        {
            return Err(waiting_is_full());
        }
        held.entry(owner.clone()).or_default().files += 1;
        Ok(Reservation {
            all: self.clone(),
            owner,
            stored,
            bytes: 0,
        })
    }
}

impl Reservation {
    pub(super) fn grow(&mut self, more: usize) -> Result<(), CapabilityError> {
        let more = i64::try_from(more).unwrap_or(i64::MAX);
        let mut held = self.all.held();
        let entry = held.entry(self.owner.clone()).or_default();
        let taken = self.stored.bytes.saturating_add(entry.bytes);
        if taken.saturating_add(more) > MAX_PENDING_BYTES {
            return Err(waiting_is_full());
        }
        entry.bytes += more;
        self.bytes += more;
        Ok(())
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let mut held = self.all.held();
        if let Some(entry) = held.get_mut(&self.owner) {
            entry.files -= 1;
            entry.bytes -= self.bytes;
            if entry.files <= 0 {
                held.remove(&self.owner);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Held, MAX_PENDING_BYTES, MAX_PENDING_FILES, Reservations};

    fn owner(user: i64) -> (String, String, i64) {
        ("default".to_owned(), "notes".to_owned(), user)
    }

    #[test]
    fn files_that_are_still_arriving_count_until_they_are_given_up() {
        let all = Reservations::default();
        let stored = Held {
            files: MAX_PENDING_FILES - 2,
            bytes: 0,
        };
        let first = all.take(owner(1), stored);
        let second = all.take(owner(1), stored);
        assert!(first.is_ok() && second.is_ok());
        assert!(all.take(owner(1), stored).is_err());
        assert!(all.take(owner(2), stored).is_ok());
        drop(first);
        assert!(all.take(owner(1), stored).is_ok());
    }

    #[test]
    fn parallel_uploads_share_the_bytes_that_are_left() {
        let all = Reservations::default();
        let stored = Held {
            files: 0,
            bytes: MAX_PENDING_BYTES - 10,
        };
        let mut first = all.take(owner(1), stored).expect("room");
        let mut second = all.take(owner(1), stored).expect("room");
        assert!(first.grow(8).is_ok());
        assert!(second.grow(8).is_err());
        drop(first);
        assert!(second.grow(8).is_ok());
    }
}
