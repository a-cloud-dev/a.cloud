mod decide;
mod entries;
mod hop;
mod snapshot;
mod uses;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use acloud_base::Result;
use acloud_base::rights::{Lease, Load, Loads, Proof, Shown};
use async_trait::async_trait;
use sqlx::{PgConnection, PgPool};

pub use decide::{Actor, PROVIDER_OFF, Verdict, Who};
use decide::{Answer, NO_ACCOUNT, NO_BINDING, NOT_ACTIVE, Question};
pub use entries::Entries;
pub use hop::Hop;
use hop::{Unbound, note_denial, why_unbound};
pub use snapshot::SNAPSHOT_READS;
use snapshot::{People, Snapshot};
pub use uses::FREE_INTERFACES;

struct EveryAccount;

#[async_trait]
impl Load for EveryAccount {
    type Snapshot = Snapshot;

    async fn load(&self, c: &mut PgConnection) -> Result<(i64, Snapshot)> {
        let snapshot = Snapshot::read(c, People::All).await?;
        Ok((snapshot.revision, snapshot))
    }
}

#[derive(Clone)]
pub struct Rights {
    db: PgPool,
    shown: Shown<Snapshot>,
    loads: Loads<Snapshot>,
    whole_loads: Loads<Snapshot>,
    database_checks: Arc<AtomicU64>,
    lease: Option<Arc<Lease>>,
}

impl Rights {
    #[must_use]
    pub fn new(db: PgPool) -> Self {
        Self {
            db,
            shown: Shown::default(),
            loads: Loads::default(),
            whole_loads: Loads::default(),
            database_checks: Arc::default(),
            lease: None,
        }
    }

    #[must_use]
    pub fn followed(&self, proof: Proof) -> Self {
        let (db, shown) = (self.db.clone(), self.shown.clone());
        let lease = Lease::follow(db.clone(), proof, shown.clone(), EveryAccount);
        Self {
            db,
            shown,
            loads: self.loads.clone(),
            whole_loads: self.whole_loads.clone(),
            database_checks: Arc::default(),
            lease: Some(Arc::new(lease)),
        }
    }

    pub async fn end_lease(&self) {
        if let Some(lease) = &self.lease {
            lease.end().await;
        }
    }

    #[must_use]
    pub const fn db(&self) -> &PgPool {
        &self.db
    }

    pub fn leased_revision(&self) -> Option<i64> {
        self.shown.revision()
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
        let is_known =
            |found: &Snapshot| matches!(found.answer(actor, question), Answer::Decided(_));
        let snapshot = self.newest(is_known).await?;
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
                Question::Enter { .. } | Question::Use { .. } => NOT_ACTIVE,
                Question::Hop { .. } => NO_BINDING,
            }),
        })
    }

    async fn newest(&self, is_known: impl Fn(&Snapshot) -> bool) -> Result<Arc<Snapshot>> {
        self.database_checks.fetch_add(1, Ordering::Relaxed);
        let load = |known| Snapshot::newest(&self.db, known);
        let newest = self.loads.begun_after_now(load).await?;
        if is_known(&newest) {
            return Ok(newest);
        }
        let load = |_| Snapshot::load(&self.db);
        self.whole_loads.begun_after_now(load).await
    }

    fn leased_answer(
        &self,
        actor: &Actor<'_>,
        question: Question<'_>,
    ) -> Option<Verdict<Option<Hop>>> {
        self.shown
            .answer(|snapshot| match snapshot.answer(actor, question) {
                Answer::Decided(verdict) => Some(verdict),
                Answer::Unknown => None,
            })
    }
}
