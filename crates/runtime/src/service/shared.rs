use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tokio::sync::Semaphore;

use crate::limits::Limits;

pub(crate) struct Shared {
    pub(super) places: Arc<Semaphore>,
    pub(super) steps: Arc<Semaphore>,
    pub(super) strangers: Arc<Strangers>,
}

impl Shared {
    pub(crate) fn new(limits: &Limits) -> Self {
        Self {
            places: Arc::new(Semaphore::new(limits.max_part_connections)),
            steps: Arc::new(Semaphore::new(limits.max_part_steps)),
            strangers: Arc::default(),
        }
    }
}

#[derive(Default)]
pub(super) struct Strangers(Mutex<HashMap<IpAddr, usize>>);

pub(super) struct Stranger {
    all: Arc<Strangers>,
    network: IpAddr,
}

impl Strangers {
    fn counts(&self) -> MutexGuard<'_, HashMap<IpAddr, usize>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn enter(self: &Arc<Self>, address: IpAddr, most: usize) -> Option<Stranger> {
        let network = network(address);
        let mut counts = self.counts();
        let count = counts.entry(network).or_default();
        if *count >= most {
            return None;
        }
        *count += 1;
        Some(Stranger {
            all: self.clone(),
            network,
        })
    }
}

impl Drop for Stranger {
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
        let all = Arc::new(Strangers::default());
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
}
