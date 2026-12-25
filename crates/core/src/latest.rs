use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

struct Kept<T> {
    value: Option<(Instant, Arc<T>)>,
    change: u64,
}

pub(crate) struct Latest<T> {
    kept: Mutex<Kept<T>>,
    lasts: Duration,
}

pub(crate) enum Found<T> {
    Fresh(Arc<T>),
    Missing { change: u64 },
}

impl<T> Latest<T> {
    pub(crate) const fn new(lasts: Duration) -> Self {
        Self {
            kept: Mutex::new(Kept {
                value: None,
                change: 0,
            }),
            lasts,
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept<T>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn find(&self) -> Found<T> {
        let kept = self.kept();
        match &kept.value {
            Some((at, value)) if at.elapsed() < self.lasts => Found::Fresh(Arc::clone(value)),
            _ => Found::Missing {
                change: kept.change,
            },
        }
    }

    pub(crate) fn keep(&self, loaded_at: u64, value: &Arc<T>) {
        let mut kept = self.kept();
        if kept.change == loaded_at {
            kept.value = Some((Instant::now(), Arc::clone(value)));
        }
    }

    pub(crate) fn invalidate(&self) {
        let mut kept = self.kept();
        kept.value = None;
        kept.change = kept.change.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_loaded_before_a_change_is_not_kept_after_it() {
        let cache = Latest::new(Duration::from_secs(60));
        let Found::Missing { change } = cache.find() else {
            panic!("nothing was kept yet");
        };

        cache.invalidate();
        cache.keep(change, &Arc::new("old"));

        let Found::Missing { change } = cache.find() else {
            panic!("the old value counts as fresh");
        };
        cache.keep(change, &Arc::new("new"));
        assert!(matches!(cache.find(), Found::Fresh(value) if *value == "new"));
    }
}
