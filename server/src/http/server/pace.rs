use std::time::Duration;

use tokio::time::Instant;

const LEAST_BYTES_PER_SECOND: u128 = 1024;
const SILENCES_PER_WINDOW: u32 = 2;

pub(super) struct Pace {
    window: Duration,
    waited: Duration,
    waiting_since: Option<Instant>,
    arrived: u128,
}

impl Pace {
    pub(super) fn new(silence: Duration) -> Self {
        Self {
            window: silence * SILENCES_PER_WINDOW,
            waited: Duration::ZERO,
            waiting_since: None,
            arrived: 0,
        }
    }

    pub(super) fn waits(&mut self) {
        self.waiting_since.get_or_insert_with(Instant::now);
    }

    pub(super) fn is_too_slow_with(&mut self, bytes: usize) -> bool {
        self.waited += self
            .waiting_since
            .take()
            .map_or(Duration::ZERO, |since| since.elapsed());
        self.arrived += bytes as u128;
        if self.waited < self.window {
            return false;
        }
        let least = self.waited.as_millis() * LEAST_BYTES_PER_SECOND / 1000;
        let is_too_slow = self.arrived < least;
        self.waited = Duration::ZERO;
        self.arrived = 0;
        is_too_slow
    }
}
