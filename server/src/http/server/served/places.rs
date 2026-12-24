use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

const IN_ALL: u32 = 32;
const PER_PERSON: u32 = 8;
const PER_PERSON_WHEN_CROWDED: u32 = 4;
const CROWDED: u32 = IN_ALL / 2;

#[derive(Default)]
pub(super) struct Places {
    taken: Mutex<HashMap<i64, u32>>,
}

pub(super) struct Place<'a> {
    places: &'a Places,
    person: i64,
}

impl Places {
    fn taken(&self) -> MutexGuard<'_, HashMap<i64, u32>> {
        self.taken.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn take(&self, person: i64) -> Option<Place<'_>> {
        let mut taken = self.taken();
        let in_all: u32 = taken.values().sum();
        let own = taken.get(&person).copied().unwrap_or(0);
        let most = if in_all < CROWDED {
            PER_PERSON
        } else {
            PER_PERSON_WHEN_CROWDED
        };
        if in_all >= IN_ALL || own >= most {
            return None;
        }
        taken.insert(person, own + 1);
        Some(Place {
            places: self,
            person,
        })
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        let mut taken = self.places.taken();
        match taken.get_mut(&self.person) {
            Some(held) if *held > 1 => *held -= 1,
            _ => {
                taken.remove(&self.person);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CROWDED, IN_ALL, PER_PERSON, PER_PERSON_WHEN_CROWDED, Places};

    #[test]
    fn one_person_cannot_take_every_place_and_places_come_back() {
        let places = Places::default();
        let held: Vec<_> = (0..PER_PERSON).filter_map(|_| places.take(1)).collect();
        assert_eq!(held.len(), PER_PERSON as usize);
        assert!(places.take(1).is_none());
        assert!(places.take(2).is_some());
        drop(held);
        assert!(places.take(1).is_some());
    }

    #[test]
    fn a_person_gets_half_as_many_once_places_run_short() {
        let places = Places::default();
        let others: Vec<_> = (0..CROWDED)
            .filter_map(|person| places.take(i64::from(person) + 10))
            .collect();
        let held: Vec<_> = (0..PER_PERSON).filter_map(|_| places.take(1)).collect();
        assert_eq!(others.len(), CROWDED as usize);
        assert_eq!(held.len(), PER_PERSON_WHEN_CROWDED as usize);
    }

    #[test]
    fn places_are_limited_in_all() {
        let places = Places::default();
        let people = i64::from(IN_ALL);
        let held: Vec<_> = (0..people)
            .filter_map(|person| places.take(person))
            .collect();
        assert_eq!(held.len(), IN_ALL as usize);
        assert!(places.take(people).is_none());
    }
}
