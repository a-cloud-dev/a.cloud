use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use sqlx::pool::PoolConnection;
use sqlx::{PgConnection, Postgres, Transaction};

use super::{Change, Resources};
use crate::{Call, Result};

#[derive(Clone, Copy, Debug)]
pub enum About<'a> {
    Anything,
    One {
        owner: &'a str,
        kind: &'a str,
        id: &'a str,
    },
    PeopleOf {
        kind: &'a str,
        id: &'a str,
    },
    Noticed(&'a [(String, String)]),
}

pub enum Reading {
    Committed(PoolConnection<Postgres>),
    Pending(Transaction<'static, Postgres>),
}

impl Deref for Reading {
    type Target = PgConnection;

    fn deref(&self) -> &PgConnection {
        match self {
            Self::Committed(connection) => connection,
            Self::Pending(tx) => tx,
        }
    }
}

impl DerefMut for Reading {
    fn deref_mut(&mut self) -> &mut PgConnection {
        match self {
            Self::Committed(connection) => connection,
            Self::Pending(tx) => tx,
        }
    }
}

impl Change {
    fn concerns(&self, invocation: &Call, about: About<'_>) -> bool {
        let touches = |kind: &str, id: &str| {
            self.resources
                .iter()
                .any(|one| one.kind == kind && one.id == id)
        };
        match about {
            About::Anything => true,
            About::One { owner, kind, id } => owner == invocation.plugin && touches(kind, id),
            About::PeopleOf { kind, id } => !self.met.is_empty() || touches(kind, id),
            About::Noticed(things) => {
                !self.met.is_empty() || things.iter().any(|(kind, id)| touches(kind, id))
            }
        }
    }
}

impl Resources {
    #[must_use]
    pub fn seeing(&self, change: &Change) -> Self {
        Self {
            db: self.db.clone(),
            rights: self.rights.clone(),
            pending: (!change.is_empty()).then(|| Arc::new(change.clone())),
        }
    }

    pub async fn reading(&self, invocation: &Call, about: About<'_>) -> Result<Reading> {
        let concerned = self
            .pending
            .as_deref()
            .filter(|change| change.concerns(invocation, about));
        let Some(change) = concerned else {
            return Ok(Reading::Committed(self.db.acquire().await?));
        };
        let needed = match about {
            About::Anything => change.all()?,
            About::One { kind, id, .. } | About::PeopleOf { kind, id } => {
                change.only(&[(kind, id)])
            }
            About::Noticed(things) => {
                let named: Vec<(&str, &str)> = things
                    .iter()
                    .map(|(kind, id)| (kind.as_str(), id.as_str()))
                    .collect();
                change.only(&named)
            }
        };
        Ok(Reading::Pending(self.holding(invocation, &needed).await?))
    }
}
