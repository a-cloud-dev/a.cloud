use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::Instant;

use crate::locked;
use crate::{Error, Result};

#[derive(Clone)]
pub(crate) struct Queue {
    places: Arc<Semaphore>,
    size: Arc<Mutex<Size>>,
    moved: Arc<Mutex<Instant>>,
}

struct Size {
    wanted: usize,
    too_many: usize,
}

pub(crate) struct Place {
    permit: Option<OwnedSemaphorePermit>,
    size: Arc<Mutex<Size>>,
    moved: Arc<Mutex<Instant>>,
}

impl Drop for Place {
    fn drop(&mut self) {
        *locked(&self.moved) = Instant::now();
        let mut size = locked(&self.size);
        if size.too_many > 0
            && let Some(permit) = self.permit.take()
        {
            size.too_many -= 1;
            permit.forget();
        }
    }
}

impl Queue {
    pub(crate) fn of(places: usize) -> Self {
        Self {
            places: Arc::new(Semaphore::new(places)),
            size: Arc::new(Mutex::new(Size {
                wanted: places,
                too_many: 0,
            })),
            moved: Arc::new(Mutex::new(Instant::now())),
        }
    }

    pub(crate) fn resize(&self, places: usize) {
        let mut size = locked(&self.size);
        let more = places.saturating_sub(size.wanted);
        let fewer = size.wanted.saturating_sub(places);
        let still_owed = size.too_many.min(more);
        self.places.add_permits(more - still_owed);
        size.too_many = size.too_many - still_owed + fewer - self.places.forget_permits(fewer);
        size.wanted = places;
    }

    pub(crate) async fn enter(&self, patience: Duration) -> Result<Place> {
        tokio::select! {
            biased;
            entered = self.places.clone().acquire_owned() => Ok(Place {
                permit: Some(entered.map_err(|_| Error::Unavailable)?),
                size: self.size.clone(),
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

pub(crate) fn none_free() -> Error {
    Error::Limit("no database connection is free".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_millis(20);

    async fn taken(queue: &Queue) -> Vec<Place> {
        let mut places = Vec::new();
        while let Ok(place) = queue.enter(SOON).await {
            places.push(place);
        }
        places
    }

    #[tokio::test]
    async fn a_queue_grows_and_shrinks_also_while_its_places_are_taken() {
        let queue = Queue::of(4);
        let mut held = taken(&queue).await;
        assert_eq!(held.len(), 4);

        queue.resize(8);
        held.extend(taken(&queue).await);
        assert_eq!(held.len(), 8);

        queue.resize(4);
        held.truncate(5);
        assert_eq!(taken(&queue).await.len(), 0);
        queue.resize(6);
        held.extend(taken(&queue).await);
        assert_eq!(held.len(), 6);
        drop(held);
        assert_eq!(taken(&queue).await.len(), 6);
        queue.resize(2);
        assert_eq!(taken(&queue).await.len(), 2);
    }
}
