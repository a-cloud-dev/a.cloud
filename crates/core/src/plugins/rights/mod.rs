mod decide;
mod entries;
mod snapshot;

use std::sync::atomic::{AtomicU64, Ordering};

use acloud_base::rights::{Lease, Load};
use async_trait::async_trait;
use sqlx::PgConnection;

use crate::error::Result;

use super::components::{ComponentHop, Unbound};
use super::{Generations, Plugins};

pub use decide::{Actor, PROVIDER_OFF, Verdict, Who};
use decide::{Answer, NO_ACCOUNT, NO_BINDING, NOT_ACTIVE, Question};
pub(crate) use entries::Entries;
use snapshot::{Accounts, Snapshot};

struct EveryAccount;

#[async_trait]
impl Load for EveryAccount {
    type Snapshot = Snapshot;

    async fn load(&self, c: &mut PgConnection) -> Result<(i64, Snapshot)> {
        let snapshot = Snapshot::read(c, Accounts::All).await?;
        Ok((snapshot.revision, snapshot))
    }
}

pub struct Rights {
    generations: Generations,
    lease: Lease<Snapshot>,
    database_checks: AtomicU64,
}

impl Plugins {
    pub fn rights(&self) -> Rights {
        let lease = Lease::follow(
            self.generations.db.clone(),
            self.proof.clone(),
            EveryAccount,
        );
        Rights {
            generations: self.generations.clone(),
            lease,
            database_checks: AtomicU64::new(0),
        }
    }
}

impl Rights {
    pub fn leased_revision(&self) -> Option<i64> {
        self.lease.revision()
    }

    pub fn database_checks(&self) -> u64 {
        self.database_checks.load(Ordering::Relaxed)
    }

    pub async fn enter(
        &self,
        actor: &Actor<'_>,
        plugin: &str,
        digest: &str,
    ) -> Result<Verdict<()>> {
        let question = Question::Enter { plugin, digest };
        Ok(match self.ask(actor, question).await? {
            Verdict::Allowed(_) => Verdict::Allowed(()),
            Verdict::Refused(reason) => Verdict::Refused(reason),
            Verdict::Unavailable(reason) => Verdict::Unavailable(reason),
        })
    }

    pub async fn hop(
        &self,
        actor: &Actor<'_>,
        consumer: &str,
        interface: &str,
    ) -> Result<Verdict<ComponentHop>> {
        let question = Question::Hop {
            consumer,
            interface,
        };
        Ok(match self.ask(actor, question).await? {
            Verdict::Allowed(Some(hop)) => Verdict::Allowed(hop),
            Verdict::Allowed(None) | Verdict::Refused(NO_BINDING) => {
                self.generations
                    .note_denial(actor.scope, actor.generation, consumer, interface)
                    .await?;
                let why = self
                    .generations
                    .why_unbound(actor.scope, actor.generation, consumer, interface)
                    .await?;
                match why {
                    Unbound::Off => Verdict::Unavailable(PROVIDER_OFF),
                    Unbound::Missing => Verdict::Unavailable(NO_BINDING),
                    Unbound::Refused => Verdict::Refused(NO_BINDING),
                }
            }
            Verdict::Refused(reason) => Verdict::Refused(reason),
            Verdict::Unavailable(reason) => Verdict::Unavailable(reason),
        })
    }

    async fn ask(
        &self,
        actor: &Actor<'_>,
        question: Question<'_>,
    ) -> Result<Verdict<Option<ComponentHop>>> {
        if let Some(verdict) = self.leased_answer(actor, question) {
            return Ok(verdict);
        }
        self.database_checks.fetch_add(1, Ordering::Relaxed);
        let asking = Accounts::Of(actor.who.person().into_iter().collect());
        let snapshot = Snapshot::load(&self.generations.db, asking).await?;
        Ok(match snapshot.answer(actor, question) {
            Answer::Decided(verdict) => verdict,
            Answer::Unknown
                if snapshot
                    .scopes
                    .get(actor.scope)
                    .is_some_and(|found| found.contains_key(&actor.generation)) =>
            {
                Verdict::Refused(NO_ACCOUNT)
            }
            Answer::Unknown => Verdict::Refused(match question {
                Question::Enter { .. } => NOT_ACTIVE,
                Question::Hop { .. } => NO_BINDING,
            }),
        })
    }

    fn leased_answer(
        &self,
        actor: &Actor<'_>,
        question: Question<'_>,
    ) -> Option<Verdict<Option<ComponentHop>>> {
        self.lease
            .answer(|snapshot| match snapshot.answer(actor, question) {
                Answer::Decided(verdict) => Some(verdict),
                Answer::Unknown => None,
            })
    }
}
