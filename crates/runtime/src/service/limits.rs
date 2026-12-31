use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::share::Pace;

const KIB: usize = 1024;
pub(super) const CHUNK: usize = 8 * KIB;

#[derive(Clone, Debug)]
pub struct ServiceLimits {
    pub servers: Arc<AtomicUsize>,
    pub max_connections: usize,
    pub max_unidentified_per_address: usize,
    pub max_line_out_bytes: usize,
    pub max_part_in_bytes: usize,
    pub max_part_held_bytes: usize,
    pub max_news_waiting: usize,
    pub max_names_per_connection: usize,
    pub max_events_waiting: usize,
    pub max_step_bytes: usize,
    pub max_steps_running: usize,
    pub max_steps_waiting: usize,
    pub max_sign_ins_running: usize,
    pub max_sign_ins_waiting: usize,
    pub max_sign_ins_per_address: usize,
    pub max_outward: usize,
    pub max_outward_per_address: usize,
    pub max_lookups: usize,
    pub connects: Pace,
    pub lookups: Pace,
    pub connect: Duration,
    pub outward_quiet: Duration,
    pub lookup: Duration,
    pub introduction: Duration,
    pub first_data: Duration,
    pub quiet: Duration,
    pub write: Duration,
    pub handshake: Duration,
    pub event_fuel: u64,
    pub event_time: Duration,
    pub computing: Duration,
    pub computing_span: Duration,
    pub first_pause: Duration,
    pub longest_pause: Duration,
    pub max_failures: u32,
    pub steady: Duration,
}

impl Default for ServiceLimits {
    fn default() -> Self {
        Self {
            servers: Arc::new(AtomicUsize::new(1)),
            max_connections: 2_000,
            max_unidentified_per_address: 20,
            max_line_out_bytes: 64 * KIB,
            max_part_in_bytes: 8 * KIB * KIB,
            max_part_held_bytes: 16 * KIB * KIB,
            max_news_waiting: 64,
            max_names_per_connection: 100,
            max_events_waiting: 32 * KIB,
            max_step_bytes: KIB * KIB,
            max_steps_running: 8,
            max_steps_waiting: 2_000,
            max_sign_ins_running: 4,
            max_sign_ins_waiting: 200,
            max_sign_ins_per_address: 10,
            max_outward: 100,
            max_outward_per_address: 10,
            max_lookups: 100,
            connects: Pace {
                at_once: 100,
                gap: Duration::from_millis(100),
            },
            lookups: Pace {
                at_once: 500,
                gap: Duration::from_millis(20),
            },
            connect: Duration::from_secs(30),
            outward_quiet: Duration::from_secs(10 * 60),
            lookup: Duration::from_secs(10),
            introduction: Duration::from_secs(5 * 60),
            first_data: Duration::from_secs(10),
            quiet: Duration::from_secs(30 * 60),
            write: Duration::from_secs(30),
            handshake: Duration::from_secs(10),
            event_fuel: 1_000_000_000,
            event_time: Duration::from_secs(10),
            computing: Duration::from_millis(500),
            computing_span: Duration::from_secs(1),
            first_pause: Duration::from_millis(100),
            longest_pause: Duration::from_secs(60),
            max_failures: 10,
            steady: Duration::from_secs(10 * 60),
        }
    }
}

pub(super) fn share_of(servers: &AtomicUsize, limit: usize) -> usize {
    limit
        .div_ceil(servers.load(Ordering::Relaxed).max(1))
        .max(1)
}

impl ServiceLimits {
    pub fn among(servers: Arc<AtomicUsize>) -> Self {
        Self {
            servers,
            ..Self::default()
        }
    }

    pub(super) fn part_in_bytes(&self) -> usize {
        self.max_part_in_bytes.max(CHUNK)
    }

    pub(super) fn pause(&self, failures: u32) -> Duration {
        self.first_pause
            .saturating_mul(1 << failures.saturating_sub(1).min(16))
            .min(self.longest_pause)
    }
}
