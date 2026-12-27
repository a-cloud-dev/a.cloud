use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use acloud_base::{Error, Result};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

const FEWEST: u32 = 4;
const MOST: u32 = 256;
const SHARE_OF_ONE: u32 = 4;

pub(super) fn parts_that_fit(folder: &Path, part_bytes: u64) -> u32 {
    let free = crate::disk_space(folder).map_or(0, |(free, _)| free);
    let half = free / 2 / part_bytes.max(1);
    u32::try_from(half).unwrap_or(MOST).clamp(FEWEST, MOST)
}

#[derive(Clone, Debug)]
pub(super) struct Room {
    all: Arc<Semaphore>,
    share: u32,
    people: Arc<Mutex<HashMap<i64, Weak<Semaphore>>>>,
}

pub(super) struct Taken {
    _own: Option<OwnedSemaphorePermit>,
    _all: OwnedSemaphorePermit,
}

impl Room {
    pub(super) fn new(places: u32) -> Self {
        let places = places.max(1);
        Self {
            all: Arc::new(Semaphore::new(places as usize)),
            share: (places / SHARE_OF_ONE).max(1),
            people: Arc::default(),
        }
    }

    pub(super) const fn share(&self) -> u32 {
        self.share
    }

    pub(super) async fn take(&self, person: Option<i64>, places: u32) -> Result<Taken> {
        let own = match person {
            Some(person) => Some(taken(self.of(person), places).await?),
            None => None,
        };
        Ok(Taken {
            _own: own,
            _all: taken(Arc::clone(&self.all), places).await?,
        })
    }

    fn of(&self, person: i64) -> Arc<Semaphore> {
        let mut people = self.people.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(own) = people.get(&person).and_then(Weak::upgrade) {
            return own;
        }
        people.retain(|_, own| own.strong_count() > 0);
        let own = Arc::new(Semaphore::new(self.share as usize));
        people.insert(person, Arc::downgrade(&own));
        own
    }
}

async fn taken(places: Arc<Semaphore>, number: u32) -> Result<OwnedSemaphorePermit> {
    let taking = places.acquire_many_owned(number);
    taking.await.map_err(|_| Error::WorkerStopped)
}

#[cfg(test)]
mod tests {
    use super::{FEWEST, MOST, parts_that_fit};

    #[test]
    fn the_number_of_parts_follows_the_free_space_of_their_folder() -> std::io::Result<()> {
        let folder = tempfile::tempdir()?;
        let (free, _) = crate::disk_space(folder.path())?;

        assert_eq!(parts_that_fit(folder.path(), 1), MOST);
        assert_eq!(parts_that_fit(folder.path(), free), FEWEST);
        let some = parts_that_fit(folder.path(), free / 40);
        assert!((18..=22).contains(&some), "{some}");
        assert_eq!(parts_that_fit(&folder.path().join("none"), 1), FEWEST);
        Ok(())
    }
}
