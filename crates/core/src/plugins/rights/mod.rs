mod decide;
mod entries;
mod lease;
mod proof;
mod raise;
mod settle;
mod snapshot;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use arc_swap::ArcSwapOption;
use tokio::sync::oneshot;

use crate::error::Result;
use crate::secret::random_token;

use super::Plugins;
use super::components::{ComponentHop, Unbound};

pub use decide::{Actor, PROVIDER_OFF, Verdict, Who};
use decide::{Answer, NO_ACCOUNT, NO_BINDING, NOT_ACTIVE, Question};
pub(crate) use entries::Entries;
use lease::{Held, Keeper};
pub(crate) use proof::Kept;
pub use proof::{Proof, Standing, WITHDRAWN_WITHIN};
pub use raise::{Raise, noting_rights};
pub(crate) use raise::{commit_rights, commit_rights_of};
pub use settle::Settlement;
use snapshot::{Accounts, Snapshot};

pub(crate) const CHANNEL_RIGHTS: &str = "acloud_plugin_rights";
const HEARTBEAT: Duration = Duration::from_millis(500);
const LEAVE: Duration = Duration::from_secs(1);
const NODE_ID_BYTES: usize = 16;

pub struct Rights {
    plugins: Plugins,
    held: Arc<ArcSwapOption<Held>>,
    database_checks: AtomicU64,
    _stop: oneshot::Sender<()>,
}

impl Plugins {
    pub fn rights(&self) -> Rights {
        let held = Arc::new(ArcSwapOption::empty());
        let (stop, stopped) = oneshot::channel();
        let keeper = Keeper {
            db: self.db.clone(),
            node: random_token(NODE_ID_BYTES),
            held: held.clone(),
            proof: self.proof.clone(),
        };
        tokio::spawn(keeper.run(stopped));
        Rights {
            plugins: self.clone(),
            held,
            database_checks: AtomicU64::new(0),
            _stop: stop,
        }
    }
}

impl Rights {
    pub fn leased_revision(&self) -> Option<i64> {
        let held = self.held.load();
        held.as_ref()
            .filter(|held| held.proven.is_current())
            .map(|held| held.proven.revision)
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
                self.plugins
                    .note_component_denial(actor.scope, actor.generation, consumer, interface)
                    .await?;
                let why = self
                    .plugins
                    .why_component_is_unbound(actor.scope, actor.generation, consumer, interface)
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
        let snapshot = Snapshot::load(&self.plugins.db, asking).await?;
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
        let held = self.held.load();
        let held = held.as_ref().filter(|held| held.proven.is_current())?;
        let answer = held.snapshot.answer(actor, question);
        match answer {
            Answer::Decided(verdict) if held.proven.is_current() => Some(verdict),
            Answer::Decided(_) | Answer::Unknown => None,
        }
    }
}
