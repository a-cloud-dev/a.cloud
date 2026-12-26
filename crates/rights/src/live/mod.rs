mod decide;
mod entries;
mod hop;
mod snapshot;

use std::sync::atomic::{AtomicU64, Ordering};

use acloud_base::Result;
use acloud_base::rights::{Lease, Load, Proof};
use async_trait::async_trait;
use sqlx::{PgConnection, PgPool};

pub use decide::{Actor, PROVIDER_OFF, Verdict, Who};
use decide::{Answer, NO_ACCOUNT, NO_BINDING, NOT_ACTIVE, Question};
pub use entries::Entries;
pub use hop::Hop;
use hop::{Unbound, note_denial, why_unbound};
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
    db: PgPool,
    lease: Lease<Snapshot>,
    database_checks: AtomicU64,
}

impl Rights {
    #[must_use]
    pub fn new(db: PgPool, proof: Proof) -> Self {
        Self {
            lease: Lease::follow(db.clone(), proof, EveryAccount),
            db,
            database_checks: AtomicU64::new(0),
        }
    }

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
    ) -> Result<Verdict<Hop>> {
        let question = Question::Hop {
            consumer,
            interface,
        };
        Ok(match self.ask(actor, question).await? {
            Verdict::Allowed(Some(hop)) => Verdict::Allowed(hop),
            Verdict::Allowed(None) | Verdict::Refused(NO_BINDING) => {
                let mut c = self.db.acquire().await?;
                note_denial(&mut c, actor.scope, actor.generation, consumer, interface).await?;
                let why =
                    why_unbound(&mut c, actor.scope, actor.generation, consumer, interface).await?;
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

    async fn ask(&self, actor: &Actor<'_>, question: Question<'_>) -> Result<Verdict<Option<Hop>>> {
        if let Some(verdict) = self.leased_answer(actor, question) {
            return Ok(verdict);
        }
        self.database_checks.fetch_add(1, Ordering::Relaxed);
        let asking = Accounts::Of(actor.who.person().into_iter().collect());
        let snapshot = Snapshot::load(&self.db, asking).await?;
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
    ) -> Option<Verdict<Option<Hop>>> {
        self.lease
            .answer(|snapshot| match snapshot.answer(actor, question) {
                Answer::Decided(verdict) => Some(verdict),
                Answer::Unknown => None,
            })
    }
}
