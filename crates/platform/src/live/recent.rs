use std::collections::VecDeque;
use std::sync::Arc;

use super::changes::LiveChange;

const REMEMBERED_MILLIS: i64 = 60_000;
const REMEMBERED: usize = 10_000;

#[derive(Debug)]
pub(super) struct Recent {
    complete_since: i64,
    changes: VecDeque<(i64, Arc<LiveChange>)>,
}

impl Recent {
    pub(super) fn new(now: i64) -> Self {
        Self {
            complete_since: now,
            changes: VecDeque::new(),
        }
    }

    pub(super) fn lost_some(&mut self, now: i64) {
        *self = Self::new(now);
    }

    pub(super) fn keep(&mut self, now: i64, change: Arc<LiveChange>) {
        self.changes.push_back((now, change));
        while let Some((at, _)) = self.changes.front()
            && (*at < now - REMEMBERED_MILLIS || self.changes.len() > REMEMBERED)
        {
            self.complete_since = self.complete_since.max(at + 1);
            self.changes.pop_front();
        }
    }

    pub(super) fn after(&self, since: i64) -> Option<Vec<Arc<LiveChange>>> {
        (since >= self.complete_since).then(|| {
            let later = self.changes.iter().filter(|(at, _)| *at >= since);
            later.map(|(_, change)| Arc::clone(change)).collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use acloud_core::capabilities::LiveSubject;

    fn change(id: &str) -> Arc<LiveChange> {
        Arc::new(LiveChange {
            tenant: "default".to_owned(),
            plugin: "notes".to_owned(),
            subject: LiveSubject {
                kind: "note".to_owned(),
                id: id.to_owned(),
            },
        })
    }

    #[test]
    fn who_comes_back_hears_what_was_missed_and_nothing_else() {
        let mut recent = Recent::new(1_000);
        recent.keep(2_000, change("before"));
        recent.keep(3_000, change("missed"));

        assert_eq!(recent.after(2_500), Some(vec![change("missed")]));
        assert_eq!(recent.after(3_001), Some(Vec::new()));
    }

    #[test]
    fn what_is_not_known_is_not_taken_for_nothing() {
        let mut recent = Recent::new(1_000);
        assert_eq!(recent.after(999), None, "before the server listened");
        recent.keep(2_000, change("old"));
        recent.keep(2_000 + REMEMBERED_MILLIS + 1, change("new"));
        assert_eq!(recent.after(2_000), None, "longer ago than remembered");
        assert_eq!(recent.after(2_001), Some(vec![change("new")]));

        recent.lost_some(90_000);

        assert_eq!(recent.after(89_999), None, "notices were lost");
        assert_eq!(recent.after(90_000), Some(Vec::new()));
    }

    #[test]
    fn a_flood_does_not_fill_the_memory() {
        let mut recent = Recent::new(0);
        for at in 1..=10_001 {
            recent.keep(at, change("many"));
        }

        assert_eq!(recent.changes.len(), REMEMBERED);
        assert_eq!(recent.after(1), None);
        assert_eq!(recent.after(2).map(|found| found.len()), Some(REMEMBERED));
    }
}
