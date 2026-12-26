use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use wash_runtime::engine::guest_memory::{GuestMemoryBudget, GuestMemoryMode};

use super::paced::Budget;
use crate::limits::Limits;

const KEPT_SHARE: usize = 4;
const COMPUTING_SPAN: Duration = Duration::from_secs(1);

pub(crate) struct Shared {
    places: Arc<Semaphore>,
    kept_places: Arc<Semaphore>,
    people: Arc<PerNetwork>,
    pub(crate) memory: Arc<GuestMemoryBudget>,
    pub(super) steps: Arc<Semaphore>,
    pub(super) strangers: Arc<PerNetwork>,
    pub(super) computing: Arc<Budget>,
}

impl Shared {
    pub(crate) fn new(limits: &Limits) -> Self {
        let kept = limits.max_part_connections / KEPT_SHARE;
        Self {
            places: Arc::new(Semaphore::new(limits.max_part_connections - kept)),
            kept_places: Arc::new(Semaphore::new(kept)),
            people: Arc::default(),
            memory: Arc::new(GuestMemoryBudget::new(
                limits.max_part_memory_bytes as u64,
                GuestMemoryMode::Enforce,
            )),
            steps: Arc::new(Semaphore::new(limits.max_part_steps)),
            strangers: Arc::default(),
            computing: Budget::new(COMPUTING_SPAN * limits.max_part_cores, COMPUTING_SPAN),
        }
    }

    pub(super) fn place(&self, address: IpAddr) -> Option<Place> {
        let open = self.places.clone().try_acquire_owned().ok();
        let kept = || {
            self.people
                .has(address)
                .then(|| self.kept_places.clone().try_acquire_owned().ok())
                .flatten()
        };
        Some(Place {
            permit: open.or_else(kept)?,
            person: None,
        })
    }

    pub(super) fn welcome(&self, place: &mut Place, address: IpAddr) {
        place.person = self.people.enter(address, usize::MAX);
        let is_open = Arc::ptr_eq(place.permit.semaphore(), &self.places);
        if is_open && let Ok(kept) = self.kept_places.clone().try_acquire_owned() {
            place.permit = kept;
        }
    }
}

pub(super) struct Place {
    permit: OwnedSemaphorePermit,
    person: Option<Counted>,
}

#[derive(Default)]
pub(super) struct PerNetwork(Mutex<HashMap<IpAddr, usize>>);

pub(super) struct Counted {
    all: Arc<PerNetwork>,
    network: IpAddr,
}

impl PerNetwork {
    fn counts(&self) -> MutexGuard<'_, HashMap<IpAddr, usize>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn has(&self, address: IpAddr) -> bool {
        self.counts().contains_key(&network(address))
    }

    pub(super) fn enter(self: &Arc<Self>, address: IpAddr, most: usize) -> Option<Counted> {
        let network = network(address);
        let mut counts = self.counts();
        let count = counts.entry(network).or_default();
        if *count >= most {
            return None;
        }
        *count += 1;
        Some(Counted {
            all: self.clone(),
            network,
        })
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        let mut counts = self.all.counts();
        if let Some(count) = counts.get_mut(&self.network) {
            *count -= 1;
            if *count == 0 {
                counts.remove(&self.network);
            }
        }
    }
}

pub(super) fn network(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(v6) => {
            let mut parts = v6.segments();
            parts[4..].fill(0);
            IpAddr::from(parts)
        }
        v4 => v4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strangers_of_one_network_are_counted_once_for_all_parts_and_given_back() {
        let all = Arc::new(PerNetwork::default());
        let enter = |address: &str| all.enter(address.parse().unwrap(), 2);
        let first = enter("2001:db8::1");
        let second = enter("2001:db8::2");
        assert!(first.is_some() && second.is_some());
        assert!(enter("2001:db8::3").is_none());
        assert!(enter("2001:db8:0:1::1").is_some());

        drop(first);

        assert!(enter("2001:db8::3").is_some());
        drop(second);
        assert!(all.counts().is_empty());
    }

    #[test]
    fn strangers_never_take_the_places_kept_for_people() {
        let shared = Shared::new(&Limits {
            max_part_connections: 8,
            ..Limits::default()
        });
        let [home, elsewhere] = ["192.0.2.1", "192.0.2.2"].map(|text| text.parse().unwrap());
        let mut mine = shared.place(home).unwrap();
        shared.welcome(&mut mine, home);

        let strangers: Vec<Place> = std::iter::from_fn(|| shared.place(elsewhere)).collect();

        assert_eq!(strangers.len(), 6);
        let again = shared.place(home);
        assert!(again.is_some());
        assert!(shared.place(home).is_none());
        drop((mine, again));
        assert!(shared.place(home).is_none());
    }
}
