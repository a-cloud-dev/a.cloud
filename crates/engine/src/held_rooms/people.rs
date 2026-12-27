use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub(super) const STREAMS_OF_PERSON: usize = 64;

type Counted = Arc<Mutex<HashMap<i64, usize>>>;

#[derive(Default)]
pub(super) struct People(Counted);

fn locked(counted: &Counted) -> MutexGuard<'_, HashMap<i64, usize>> {
    counted.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) struct Turn {
    counted: Counted,
    person: i64,
}

impl People {
    pub(super) fn enter(&self, person: i64) -> Option<Turn> {
        let mut counted = locked(&self.0);
        let open = counted.entry(person).or_default();
        if *open >= STREAMS_OF_PERSON {
            return None;
        }
        *open += 1;
        drop(counted);
        Some(Turn {
            counted: Arc::clone(&self.0),
            person,
        })
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut counted = locked(&self.counted);
        if let Some(open) = counted.get_mut(&self.person) {
            *open -= 1;
            if *open == 0 {
                counted.remove(&self.person);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_opens_no_more_streams_than_allowed_and_a_closed_one_makes_room() {
        let people = People::default();
        let mut open: Vec<Turn> = std::iter::from_fn(|| people.enter(1)).take(100).collect();

        assert_eq!(open.len(), STREAMS_OF_PERSON);
        assert!(people.enter(2).is_some(), "another person is kept out");
        open.pop();
        assert!(people.enter(1).is_some());
    }
}
