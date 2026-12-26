use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use acloud_base::{Error, Result};

const MAX_KEYS: usize = 100_000;

#[derive(Clone)]
pub struct Throttle {
    failures: Arc<Mutex<HashMap<String, Window>>>,
    limit: u32,
    window: Duration,
}

#[derive(Clone, Copy)]
struct Window {
    count: u32,
    started: Instant,
}

impl Throttle {
    pub fn new(limit: u32, window: Duration) -> Self {
        Self {
            failures: Arc::default(),
            limit,
            window,
        }
    }

    pub fn check(&self, key: &str) -> Result<()> {
        let failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        let is_blocked = failures.get(key).is_some_and(|entry| {
            entry.started.elapsed() < self.window && entry.count >= self.limit
        });

        if is_blocked {
            Err(Error::Throttled)
        } else {
            Ok(())
        }
    }

    pub fn record_failure(&self, key: &str) {
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        if failures.len() >= MAX_KEYS {
            failures.retain(|_, entry| entry.started.elapsed() < self.window);
        }
        let previous = failures
            .get(key)
            .copied()
            .filter(|entry| entry.started.elapsed() < self.window)
            .unwrap_or(Window {
                count: 0,
                started: Instant::now(),
            });
        failures.insert(
            key.to_owned(),
            Window {
                count: previous.count + 1,
                ..previous
            },
        );
    }

    pub fn clear(&self, key: &str) {
        self.failures
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key);
    }
}
