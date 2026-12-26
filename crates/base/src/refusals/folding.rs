use std::collections::HashMap;

use super::Refusal;

const KEYS: usize = 1024;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Taken {
    First,
    Folded,
    Full,
}

#[derive(Default)]
pub(super) struct Folding {
    again: HashMap<Refusal, u64>,
}

impl Folding {
    pub(super) fn take(&mut self, refusal: &Refusal) -> Taken {
        if let Some(times) = self.again.get_mut(refusal) {
            *times += 1;
            return Taken::Folded;
        }
        if self.again.len() >= KEYS {
            return Taken::Full;
        }
        self.again.insert(refusal.clone(), 0);
        Taken::First
    }

    pub(super) fn finish(&mut self) -> Vec<(Refusal, u64)> {
        std::mem::take(&mut self.again)
            .into_iter()
            .filter(|(_, times)| *times > 0)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Folding, KEYS, Taken};
    use crate::Actor;
    use crate::refusals::Refusal;

    fn refusal(object: i64) -> Refusal {
        Refusal {
            actor: Actor::Person(1),
            action: "files.share.link".to_owned(),
            kind: "system",
            object,
            rule: Some(7),
            reason: "the rule \"No links\"".to_owned(),
        }
    }

    #[test]
    fn equal_refusals_of_a_minute_are_one_row_with_their_number() {
        let mut folding = Folding::default();

        assert_eq!(folding.take(&refusal(1)), Taken::First);
        assert_eq!(folding.take(&refusal(1)), Taken::Folded);
        assert_eq!(folding.take(&refusal(1)), Taken::Folded);
        assert_eq!(folding.take(&refusal(2)), Taken::First);

        assert_eq!(folding.finish(), [(refusal(1), 2)]);
        assert_eq!(folding.take(&refusal(1)), Taken::First);
    }

    #[test]
    fn more_keys_than_fit_are_told_and_known_ones_still_count() {
        let mut folding = Folding::default();
        for object in (0_i64..).take(KEYS) {
            assert_eq!(folding.take(&refusal(object)), Taken::First);
        }

        assert_eq!(folding.take(&refusal(-1)), Taken::Full);
        assert_eq!(folding.take(&refusal(0)), Taken::Folded);
    }
}
