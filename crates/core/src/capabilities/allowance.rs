use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::secret::unix_now;

const SIGNATURES_A_MINUTE: u32 = 600;
const KEYS_A_MINUTE: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Spent {
    Signature,
    Key,
}

impl Spent {
    const fn most(self) -> u32 {
        match self {
            Self::Signature => SIGNATURES_A_MINUTE,
            Self::Key => KEYS_A_MINUTE,
        }
    }

    const fn refusal(self) -> &'static str {
        match self {
            Self::Signature => "600 signatures a minute at most",
            Self::Key => "10 new keys a minute at most",
        }
    }
}

type Counted = HashMap<(String, Spent), (i64, u32)>;

#[derive(Clone, Default)]
pub(super) struct Allowance(Arc<Mutex<Counted>>);

impl Allowance {
    fn take(&self, plugin: &str, spent: Spent, minute: i64) -> bool {
        let mut counted = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = counted
            .entry((plugin.to_owned(), spent))
            .or_insert((minute, 0));
        if entry.0 != minute {
            *entry = (minute, 0);
        }
        if entry.1 >= spent.most() {
            return false;
        }
        entry.1 += 1;
        true
    }
}

impl Capabilities {
    pub(super) fn spend(&self, invocation: &Invocation, spent: Spent) -> CapabilityResult<()> {
        if self
            .allowance
            .take(&invocation.plugin, spent, unix_now() / 60)
        {
            Ok(())
        } else {
            Err(CapabilityError::Limit(spent.refusal().into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_signs_600_times_a_minute_and_again_in_the_next_one() {
        let allowance = Allowance::default();

        let first = (0..601)
            .filter(|_| allowance.take("mail", Spent::Signature, 1))
            .count();

        assert_eq!(first, 600);
        assert!(allowance.take("notes", Spent::Signature, 1));
        assert!(allowance.take("mail", Spent::Key, 1));
        assert!(allowance.take("mail", Spent::Signature, 2));
    }
}
