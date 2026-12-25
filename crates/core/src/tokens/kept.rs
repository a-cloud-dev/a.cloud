use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::Tokens;
use crate::Result;
use crate::identity::second_factor_applies;
use crate::users::User;

const STILL_SIGNED_IN: &str = include_str!("../../sql/tokens/still_signed_in.sql");
const NOTED_AGAIN_AFTER: Duration = Duration::from_secs(30);
const MAX_KEPT: usize = 10_000;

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
pub(super) struct SignIns(Mutex<HashMap<Key, (SignIn, Instant)>>);

impl SignIns {
    fn find(&self, key: &Key) -> Option<SignIn> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .filter(|(_, since)| since.elapsed() < NOTED_AGAIN_AFTER)
            .map(|(sign_in, _)| sign_in.clone())
    }

    fn forget(&self, key: &Key) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key);
    }

    pub(super) fn keep(&self, key: Key, sign_in: SignIn) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() >= MAX_KEPT {
            kept.retain(|_, (_, since)| since.elapsed() < NOTED_AGAIN_AFTER);
        }
        if kept.len() < MAX_KEPT {
            kept.insert(key, (sign_in, Instant::now()));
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
        let needs_more = found.is_some()
            && password.is_some()
            && second_factor_applies(&self.db, sign_in.person).await?;
        if found.is_none() || needs_more {
            self.kept.forget(key);
            return Ok(None);
        }
        Ok(found)
    }
}
