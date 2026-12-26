use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::kept::Key;

type Turn = Arc<tokio::sync::Mutex<()>>;

#[derive(Clone, Default)]
pub(super) struct Flights(Arc<Mutex<HashMap<Key, Turn>>>);

pub(super) struct Flight {
    flights: Flights,
    key: Key,
    pub(super) turn: Turn,
}

impl Flights {
    fn open(&self) -> MutexGuard<'_, HashMap<Key, Turn>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn board(&self, key: Key) -> Flight {
        Flight {
            flights: self.clone(),
            key,
            turn: Arc::clone(self.open().entry(key).or_default()),
        }
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        let mut open = self.flights.open();
        if Arc::strong_count(&self.turn) <= 2 {
            open.remove(&self.key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_cancelled_sign_in_leaves_nothing_behind() {
        let flights = Flights::default();
        let first = flights.board([1; 32]);
        let held = first.turn.lock().await;
        let waiting = flights.clone();
        let cancelled = tokio::spawn(async move {
            let flight = waiting.board([1; 32]);
            let _turn = flight.turn.lock().await;
        });
        tokio::task::yield_now().await;

        cancelled.abort();
        let _ = cancelled.await;
        assert_eq!(flights.open().len(), 1, "the first is still on its way");
        drop(held);
        drop(first);

        assert!(flights.open().is_empty());
    }
}
