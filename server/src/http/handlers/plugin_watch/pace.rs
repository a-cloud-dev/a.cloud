use std::time::Duration;

use tokio::time::Instant;

const TOGETHER: Duration = Duration::from_millis(10);
const APART: Duration = Duration::from_millis(200);

#[derive(Default)]
pub(super) struct Pace {
    sent: Option<Instant>,
}

impl Pace {
    pub(super) fn due(&self, now: Instant) -> Instant {
        let soonest = now + TOGETHER;
        self.sent.map_or(soonest, |sent| soonest.max(sent + APART))
    }

    pub(super) fn sent(&mut self, now: Instant) {
        self.sent = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: Duration = Duration::from_millis(1);

    fn loads(changes: impl Iterator<Item = Instant>) -> Vec<Instant> {
        let mut pace = Pace::default();
        let mut due: Option<Instant> = None;
        let mut loads = Vec::new();
        for now in changes {
            if let Some(at) = due.filter(|at| *at <= now) {
                pace.sent(at);
                loads.push(at);
                due = None;
            }
            due = due.or_else(|| Some(pace.due(now)));
        }
        loads.extend(due);
        loads
    }

    #[test]
    fn the_first_change_waits_only_for_those_of_the_same_moment() {
        let now = Instant::now();

        assert_eq!(loads([now, now + MILLI].into_iter()), [now + TOGETHER]);
    }

    #[test]
    fn what_follows_a_load_closely_is_gathered() {
        let now = Instant::now();

        let loads = loads([now, now + 50 * MILLI, now + 90 * MILLI].into_iter());

        assert_eq!(loads, [now + TOGETHER, now + TOGETHER + APART]);
    }

    #[test]
    fn a_burst_of_fifty_changes_loads_the_page_a_few_times() {
        let now = Instant::now();

        let loads = loads((0..50).map(|index| now + index * 20 * MILLI));

        assert_eq!(loads.len(), 6);
    }
}
