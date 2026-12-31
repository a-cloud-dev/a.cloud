use std::collections::BTreeMap;
use std::io::Write;
use std::time::Duration;

#[derive(Default)]
pub struct Tally {
    answers: BTreeMap<&'static str, Vec<u64>>,
    faults: BTreeMap<String, usize>,
}

impl Tally {
    pub fn answered(&mut self, what: &'static str, took: Duration) {
        let micros = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
        self.answers.entry(what).or_default().push(micros);
    }

    pub fn failed(&mut self, why: String) {
        *self.faults.entry(why).or_default() += 1;
    }

    pub fn join(mut self, other: Self) -> Self {
        for (what, mut times) in other.answers {
            self.answers.entry(what).or_default().append(&mut times);
        }
        for (why, count) in other.faults {
            *self.faults.entry(why).or_default() += count;
        }
        self
    }

    pub fn count(&self) -> usize {
        self.answers.values().map(Vec::len).sum()
    }

    pub fn faults(&self) -> usize {
        self.faults.values().sum()
    }

    pub fn fault_share(&self) -> f64 {
        let all = self.count() + self.faults();
        if all == 0 {
            return 1.0;
        }
        self.faults() as f64 / all as f64
    }

    pub fn millis(&self, only: &str, percent: usize) -> f64 {
        let mut times: Vec<u64> = self
            .answers
            .iter()
            .filter(|(what, _)| what.starts_with(only))
            .flat_map(|(_, times)| times.iter().copied())
            .collect();
        times.sort_unstable();
        let last = times.len().saturating_sub(1);
        let place = (times.len() * percent).div_ceil(100).saturating_sub(1);
        times
            .get(place.min(last))
            .map_or(0.0, |micros| *micros as f64 / 1000.0)
    }

    pub fn write(&self, seconds: f64, out: &mut impl Write) -> std::io::Result<()> {
        writeln!(
            out,
            "{:<18} {:>8} {:>8} {:>8} {:>8} {:>8}",
            "what", "count", "per s", "p50 ms", "p95 ms", "p99 ms"
        )?;
        for (what, times) in &self.answers {
            writeln!(
                out,
                "{what:<18} {:>8} {:>8.1} {:>8.0} {:>8.0} {:>8.0}",
                times.len(),
                times.len() as f64 / seconds,
                self.millis(what, 50),
                self.millis(what, 95),
                self.millis(what, 99)
            )?;
        }
        for (why, count) in &self.faults {
            writeln!(out, "FAULT {count:>6} times: {why}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_and_faults_are_counted_over_all_people() {
        let mut first = Tally::default();
        for millis in 1..=50 {
            first.answered("chat.read", Duration::from_millis(millis));
        }
        let mut second = Tally::default();
        for millis in 51..=100 {
            second.answered("chat.read", Duration::from_millis(millis));
        }
        second.failed("status 503".to_owned());

        let all = first.join(second);

        assert_eq!(all.count(), 100);
        assert!((all.millis("chat", 95) - 95.0).abs() < f64::EPSILON);
        assert!((all.millis("chat", 50) - 50.0).abs() < f64::EPSILON);
        assert!(all.millis("mail", 95).abs() < f64::EPSILON);
        assert!((all.fault_share() - 1.0 / 101.0).abs() < 1e-9);
    }
}
