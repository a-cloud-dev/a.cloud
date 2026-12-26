use async_trait::async_trait;
use sqlx::PgConnection;

use crate::refusals::Refusal;
use crate::{Error, Result};

pub const ADMINISTER: &str = "system.administer";
pub const ADMINISTRATION: [&str; 2] = [ADMINISTER, "iam.manage"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Actor {
    Person(i64),
    Agent { person: i64, token: Option<i64> },
    Link(i64),
}

impl Actor {
    #[must_use]
    pub const fn account(self) -> Option<i64> {
        match self {
            Self::Person(id) | Self::Agent { person: id, .. } => Some(id),
            Self::Link(_) => None,
        }
    }

    #[must_use]
    pub const fn token(self) -> Option<i64> {
        match self {
            Self::Agent { token, .. } => token,
            Self::Person(_) | Self::Link(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Keys<'a> {
    OfPerson,
    Tokens(&'a [String]),
}

#[derive(Clone, Copy)]
pub struct Ctx<'a> {
    pub actor: Actor,
    pub gate: &'a dyn Gate,
    pub keys: Keys<'a>,
}

impl<'a> Ctx<'a> {
    pub fn person(id: i64, gate: &'a dyn Gate) -> Self {
        Self {
            actor: Actor::Person(id),
            gate,
            keys: Keys::OfPerson,
        }
    }

    pub fn link(id: i64, gate: &'a dyn Gate) -> Self {
        Self {
            actor: Actor::Link(id),
            gate,
            keys: Keys::OfPerson,
        }
    }

    pub fn agent(person: i64, token: Option<i64>, gate: &'a dyn Gate) -> Self {
        Self {
            actor: Actor::Agent { person, token },
            ..Self::person(person, gate)
        }
    }

    pub const fn require_person(&self) -> Result<i64> {
        match self.actor.account() {
            Some(id) => Ok(id),
            None => Err(Error::Forbidden),
        }
    }

    pub async fn require(&self, c: &mut PgConnection, action: &str) -> Result<()> {
        match self.gate.allows(c, self.actor, action).await? {
            Verdict::Allowed => return Ok(()),
            Verdict::Refused(Some(refusal)) => self.gate.refused(refusal),
            Verdict::Refused(None) => {}
        }
        Err(Error::Forbidden)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Allowed,
    Refused(Option<Refusal>),
}

#[async_trait]
pub trait Gate: Send + Sync {
    async fn allows(&self, c: &mut PgConnection, actor: Actor, action: &str) -> Result<Verdict>;

    fn refused(&self, refusal: Refusal);

    async fn lenses(&self, c: &mut PgConnection, actors: &[Actor]) -> Result<Vec<Lens>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lens([i32; 32]);

impl Lens {
    pub fn new(left_of: impl Fn(i32) -> i32) -> Self {
        let mut left = [0; 32];
        for (slot, held) in left.iter_mut().zip(0..) {
            *slot = left_of(held);
        }
        Self(left)
    }

    pub fn left_of(&self, held: i32) -> i32 {
        usize::try_from(held)
            .ok()
            .and_then(|held| self.0.get(held))
            .copied()
            .unwrap_or_default()
    }

    pub const fn table(&self) -> &[i32] {
        &self.0
    }
}
