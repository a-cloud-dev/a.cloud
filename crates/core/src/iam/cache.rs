use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::Rule;

const TTL: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Kept {
    loaded: Option<Instant>,
    rules: Arc<Vec<Rule>>,
    change: u64,
}

#[derive(Default)]
pub(super) struct RulesCache(Mutex<Kept>);

pub(super) enum Found {
    Fresh(Arc<Vec<Rule>>),
    Missing { change: u64 },
}

impl RulesCache {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn find(&self) -> Found {
        let kept = self.kept();
        if kept.loaded.is_some_and(|at| at.elapsed() < TTL) {
            Found::Fresh(Arc::clone(&kept.rules))
        } else {
            Found::Missing {
                change: kept.change,
            }
        }
    }

    pub(super) fn keep(&self, loaded_at: u64, rules: &Arc<Vec<Rule>>) {
        let mut kept = self.kept();
        if kept.change == loaded_at {
            kept.rules = Arc::clone(rules);
            kept.loaded = Some(Instant::now());
        }
    }

    pub(super) fn invalidate(&self) {
        let mut kept = self.kept();
        kept.loaded = None;
        kept.change = kept.change.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_loaded_before_a_change_are_not_kept_after_it() {
        let cache = RulesCache::default();
        let Found::Missing { change } = cache.find() else {
            panic!("nothing was kept yet");
        };

        cache.invalidate();
        cache.keep(change, &Arc::default());

        let Found::Missing { change } = cache.find() else {
            panic!("the old rules count as fresh");
        };
        cache.keep(change, &Arc::default());
        assert!(matches!(cache.find(), Found::Fresh(_)));
    }
}
