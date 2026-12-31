use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use acloud_base::secret::unix_now;
use acloud_core::servers::Duties;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

const SIGNATURES_A_MINUTE: u32 = 600;
const KEYS_A_MINUTE: u32 = 10;
const NOTICES_AN_HOUR: u32 = 50_000;
const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Spent {
    Signature,
    Key,
    Notice,
}

impl Spent {
    const fn most(self) -> u32 {
        match self {
            Self::Signature => SIGNATURES_A_MINUTE,
            Self::Key => KEYS_A_MINUTE,
            Self::Notice => NOTICES_AN_HOUR,
        }
    }

    const fn window(self) -> i64 {
        match self {
            Self::Signature | Self::Key => MINUTE,
            Self::Notice => HOUR,
        }
    }

    const fn refusal(self) -> &'static str {
        match self {
            Self::Signature => "600 signatures a minute at most",
            Self::Key => "10 new keys a minute at most",
            Self::Notice => "50000 notices an hour at most, each person counts",
        }
    }
}

type Counted = HashMap<(String, Spent), (i64, u32)>;

#[derive(Clone, Default)]
pub(crate) struct Allowance {
    counted: Arc<Mutex<Counted>>,
    duties: Duties,
}

impl Allowance {
    pub fn among(duties: Duties) -> Self {
        Self {
            duties,
            ..Self::default()
        }
    }

    pub fn spend(&self, by: &Invocation, spent: Spent) -> CapabilityResult<()> {
        self.spend_many(by, spent, 1)
    }

    pub fn spend_many(&self, by: &Invocation, spent: Spent, amount: u32) -> CapabilityResult<()> {
        if self.take(&by.plugin, (spent, amount), unix_now()) {
            Ok(())
        } else {
            Err(CapabilityError::Limit(spent.refusal().into()))
        }
    }

    fn take(&self, plugin: &str, (spent, amount): (Spent, u32), now: i64) -> bool {
        let window = now / spent.window();
        let mut counted = self.counted.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = counted
            .entry((plugin.to_owned(), spent))
            .or_insert((window, 0));
        if entry.0 != window {
            *entry = (window, 0);
        }
        let wanted = entry.1.saturating_add(amount);
        let most = self.duties.now().portion(plugin, spent.most() as usize);
        if wanted as usize > most {
            return false;
        }
        entry.1 = wanted;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use acloud_core::servers::{Duty, Seen};

    fn of_servers(pool: &str, servers: &[(&str, usize)]) -> Duty {
        let servers = servers
            .iter()
            .map(|(pool, count)| ((*pool).to_owned(), *count))
            .collect();
        Duty {
            pool: pool.to_owned(),
            seen: Seen {
                servers,
                ..Seen::default()
            },
        }
    }

    #[test]
    fn a_plugin_signs_600_times_a_minute_and_again_in_the_next_one() {
        let allowance = Allowance::default();

        let first = (0..601)
            .filter(|_| allowance.take("mail", (Spent::Signature, 1), 60))
            .count();

        assert_eq!(first, 600);
        assert!(allowance.take("notes", (Spent::Signature, 1), 60));
        assert!(allowance.take("mail", (Spent::Key, 1), 60));
        assert!(allowance.take("mail", (Spent::Signature, 1), 120));
    }

    #[test]
    fn two_servers_share_what_an_app_may_sign() {
        let allowance = Allowance::among(Duties::of(of_servers("", &[("", 2)])));

        let signed = (0..601)
            .filter(|_| allowance.take("mail", (Spent::Signature, 1), 60))
            .count();

        assert_eq!(signed, 300);
    }

    #[test]
    fn an_app_with_servers_of_its_own_signs_mostly_there() {
        let servers = [("", 2), ("mails", 1)];
        let signs = |pool, app| {
            let mut duty = of_servers(pool, &servers);
            duty.seen.signs = [("mails".to_owned(), "apps".to_owned())].into();
            duty.seen.pools = [("mails".to_owned(), ["mail".to_owned()].into())].into();
            let allowance = Allowance::among(Duties::of(duty));
            (0..601)
                .filter(|_| allowance.take(app, (Spent::Signature, 1), 60))
                .count()
        };

        assert_eq!([signs("mails", "mail"), signs("", "mail")], [540, 30]);
        assert_eq!([signs("mails", "notes"), signs("", "notes")], [200, 200]);
    }

    #[test]
    fn notices_of_an_app_are_bounded_by_the_people_told_in_an_hour() {
        let allowance = Allowance::default();
        let tell = |people, now| allowance.take("chat", (Spent::Notice, people), now);

        assert!((0..10).all(|minute| tell(5_000, minute * MINUTE)));
        assert!(!tell(1, 59 * MINUTE));
        assert!(allowance.take("notes", (Spent::Notice, 1), 59 * MINUTE));
        assert!(tell(5_000, HOUR));
    }
}
