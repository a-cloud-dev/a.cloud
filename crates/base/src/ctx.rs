use async_trait::async_trait;
use sqlx::PgConnection;

use crate::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Actor {
    Person(i64),
    Link(i64),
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

    pub const fn require_person(&self) -> Result<i64> {
        match self.actor {
            Actor::Person(id) => Ok(id),
            Actor::Link(_) => Err(Error::Forbidden),
        }
    }

    pub async fn require(&self, c: &mut PgConnection, action: &str) -> Result<()> {
        if self.gate.allows(c, self.actor, action).await? {
            Ok(())
        } else {
            Err(Error::Forbidden)
        }
    }
}

#[async_trait]
pub trait Gate: Send + Sync {
    async fn allows(&self, c: &mut PgConnection, actor: Actor, action: &str) -> Result<bool>;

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
