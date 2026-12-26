use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use tokio::time::{Instant, sleep_until};

use super::Tokens;
use crate::Result;
use crate::identity::{Policy, second_factor_applies};
use crate::users::User;

const STILL_SIGNED_IN: &str = include_str!("../../sql/tokens/still_signed_in.sql");
const NOTED_AGAIN_AFTER: Duration = Duration::from_secs(30);
const MAX_KEPT: usize = 10_000;
const MAX_OF_PERSON: usize = 64;

pub(super) type Key = [u8; 32];

#[derive(Clone)]
pub(super) enum By {
    AppPassword(i64),
    Password(String),
}

#[derive(Clone)]
pub(super) struct SignIn {
    pub(super) person: i64,
    pub(super) by: By,
}

#[derive(Default)]
struct Kept {
    of: HashMap<Key, (SignIn, Instant)>,
    is_swept: bool,
}

impl Kept {
    fn drop_old(&mut self) {
        self.of
            .retain(|_, (_, since)| since.elapsed() < NOTED_AGAIN_AFTER);
    }

    fn make_room(&mut self, person: i64) {
        let of_person = self.of.iter().filter(|(_, (one, _))| one.person == person);
        let mut of_person: Vec<(Instant, Key)> =
            of_person.map(|(key, (_, since))| (*since, *key)).collect();
        if of_person.len() < MAX_OF_PERSON {
            return;
        }
        of_person.sort_unstable();
        if let Some((_, oldest)) = of_person.first() {
            self.of.remove(oldest);
        }
    }
}

pub(super) struct SignIns {
    secret: Key,
    kept: Arc<Mutex<Kept>>,
}

impl Default for SignIns {
    fn default() -> Self {
        Self {
            secret: rand::random(),
            kept: Arc::default(),
        }
    }
}

fn locked(kept: &Mutex<Kept>) -> MutexGuard<'_, Kept> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

fn next_sweep(kept: &Mutex<Kept>) -> Option<Instant> {
    let mut kept = locked(kept);
    kept.drop_old();
    let oldest = kept.of.values().map(|(_, since)| *since).min();
    kept.is_swept = oldest.is_some();
    oldest.map(|oldest| oldest + NOTED_AGAIN_AFTER)
}

async fn sweep(kept: Weak<Mutex<Kept>>) {
    while let Some(due) = kept.upgrade().and_then(|kept| next_sweep(&kept)) {
        sleep_until(due).await;
    }
}

impl SignIns {
    pub(super) fn key(&self, login: &str, secret: &str) -> Key {
        let said = format!("{}\0{secret}", login.to_lowercase());
        *blake3::keyed_hash(&self.secret, said.as_bytes()).as_bytes()
    }

    fn find(&self, key: &Key) -> Option<SignIn> {
        locked(&self.kept)
            .of
            .get(key)
            .filter(|(_, since)| since.elapsed() < NOTED_AGAIN_AFTER)
            .map(|(sign_in, _)| sign_in.clone())
    }

    fn forget(&self, key: &Key) {
        locked(&self.kept).of.remove(key);
    }

    pub(super) fn keep(&self, key: Key, sign_in: SignIn) {
        let mut kept = locked(&self.kept);
        kept.make_room(sign_in.person);
        if kept.of.len() >= MAX_KEPT {
            return;
        }
        kept.of.insert(key, (sign_in, Instant::now()));
        if !std::mem::replace(&mut kept.is_swept, true) {
            tokio::spawn(sweep(Arc::downgrade(&self.kept)));
        }
    }
}

impl Tokens {
    pub(super) async fn signed_in_before(&self, key: &Key, login: &str) -> Result<Option<User>> {
        let Some(sign_in) = self.kept.find(key) else {
            return Ok(None);
        };
        let (app_password, password) = match &sign_in.by {
            By::AppPassword(id) => (Some(*id), None),
            By::Password(hash) => (None, Some(hash.as_str())),
        };
        let found: Option<User> = sqlx::query_as(STILL_SIGNED_IN)
            .bind(sign_in.person)
            .bind(login)
            .bind(app_password)
            .bind(password)
            .fetch_optional(&self.db)
            .await?;
        let needs_more = match &found {
            Some(user) if password.is_some() => {
                let closed = Policy::new(self.db.clone());
                closed.refuses_password(user.is_admin).await?
                    || second_factor_applies(&self.db, user.id).await?
            }
            _ => false,
        };
        if found.is_none() || needs_more {
            self.kept.forget(key);
            return Ok(None);
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by(person: i64) -> SignIn {
        let by = By::AppPassword(1);
        SignIn { person, by }
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_of_a_sign_in_stays_longer_than_it_is_used() {
        let kept = SignIns::default();
        let (first, second) = (kept.key("ann", "one"), kept.key("ann", "two"));
        kept.keep(first, by(1));
        tokio::time::sleep(NOTED_AGAIN_AFTER / 2).await;
        kept.keep(second, by(1));

        tokio::time::sleep(NOTED_AGAIN_AFTER / 2 + Duration::from_millis(5)).await;
        assert_eq!(locked(&kept.kept).of.len(), 1);
        assert!(kept.find(&second).is_some());
        tokio::time::sleep(NOTED_AGAIN_AFTER / 2).await;

        assert!(locked(&kept.kept).of.is_empty());
        assert!(!locked(&kept.kept).is_swept);
    }

    #[tokio::test]
    async fn one_person_pushes_out_only_the_own_oldest_sign_in() {
        let kept = SignIns::default();
        let other = kept.key("bob", "one");
        kept.keep(other, by(2));
        let keys: Vec<Key> = (0..=MAX_OF_PERSON)
            .map(|number| kept.key("ann", &number.to_string()))
            .collect();

        for key in &keys {
            kept.keep(*key, by(1));
        }

        assert!(kept.find(&other).is_some());
        assert!(kept.find(&keys[0]).is_none());
        assert!(keys[1..].iter().all(|key| kept.find(key).is_some()));
    }

    #[test]
    fn a_kept_name_says_nothing_outside_this_process() {
        let (one, other) = (SignIns::default(), SignIns::default());

        assert_eq!(one.key("Ann", "one"), one.key("ann", "one"));
        assert_ne!(one.key("ann", "one"), other.key("ann", "one"));
    }
}
