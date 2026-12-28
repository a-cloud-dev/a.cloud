mod pending;
pub(crate) mod wire;
use acloud_store::{Rows, Session, Value};

use crate::Host;
use crate::blobs::CallBlobs;
use crate::events::told::told_effect;
use crate::live::LiveDocument;
use crate::live::changed::changed_effect;
use crate::search::indexing::{entry_effect, removal_effect};
use crate::transactions::pending::Pending;
use crate::work::{self, Effect, NewJob, require_queue_room};
use crate::{FoundEntry, FoundPage, Sifted};
use crate::{Notice, SearchEntry};
use acloud_rights::resources::RoomGuard;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

const MAX_EFFECTS: usize = 1000;
const MAX_EFFECT_BYTES: usize = 1024 * 1024;
const MAX_SAVEPOINTS: usize = 16;

pub struct PlatformTransaction {
    capabilities: Host,
    invocation: Invocation,
    sql: Session,
    pending: Pending,
    marks: Vec<Pending>,
    waiting: Option<usize>,
    is_open_without_store: bool,
}

impl PlatformTransaction {
    pub fn new(capabilities: Host, invocation: Invocation, sql: Session) -> Self {
        Self {
            capabilities,
            invocation,
            sql,
            pending: Pending::default(),
            marks: Vec::new(),
            waiting: None,
            is_open_without_store: false,
        }
    }

    pub fn is_open(&self) -> bool {
        self.is_open_without_store || self.sql.holds_transaction()
    }

    pub async fn query(&mut self, statement: &str, parameters: &[Value]) -> CapabilityResult<Rows> {
        Ok(self.sql.query(statement, parameters).await?)
    }

    pub async fn begin(&mut self) -> CapabilityResult<()> {
        if self.is_open() {
            return Err(CapabilityError::Invalid(
                "a transaction is already open".into(),
            ));
        }
        self.forget();
        if self.sql.has_store().await? {
            Ok(self.sql.begin().await?)
        } else {
            self.is_open_without_store = true;
            Ok(())
        }
    }

    pub async fn commit(&mut self) -> CapabilityResult<()> {
        let effects = std::mem::take(&mut self.pending).effects;
        self.forget();
        if std::mem::take(&mut self.is_open_without_store) {
            return self
                .capabilities
                .work
                .apply(&self.invocation, &effects)
                .await;
        }
        if effects.is_empty() {
            return Ok(self.sql.commit().await?);
        }
        let scope = &self.invocation.scope;
        Ok(self.sql.commit_emitting(scope, &effects).await?)
    }

    fn forget(&mut self) {
        self.pending = Pending::default();
        self.marks.clear();
        self.waiting = None;
    }

    pub async fn rollback(&mut self) -> CapabilityResult<()> {
        self.forget();
        if std::mem::take(&mut self.is_open_without_store) {
            return Ok(());
        }
        Ok(self.sql.rollback().await?)
    }

    pub async fn savepoint(&mut self) -> CapabilityResult<()> {
        if !self.is_open() {
            return Err(CapabilityError::Invalid("no transaction is open".into()));
        }
        if self.marks.len() >= MAX_SAVEPOINTS {
            return Err(CapabilityError::Limit(
                "at most 16 savepoints are open at once".into(),
            ));
        }
        if !self.is_open_without_store {
            self.sql.savepoint().await?;
        }
        self.marks.push(self.pending.clone());
        Ok(())
    }

    fn marked(&mut self) -> CapabilityResult<Pending> {
        self.marks
            .pop()
            .ok_or_else(|| CapabilityError::Invalid("no savepoint is open".into()))
    }

    pub async fn release_savepoint(&mut self) -> CapabilityResult<()> {
        let before = self.marked()?;
        if self.is_open_without_store {
            return Ok(());
        }
        let outcome = self.sql.release_savepoint().await;
        if outcome.is_err() {
            self.pending = before;
        }
        Ok(outcome?)
    }

    pub async fn rollback_to_savepoint(&mut self) -> CapabilityResult<()> {
        self.pending = self.marked()?;
        if self.is_open_without_store {
            return Ok(());
        }
        Ok(self.sql.rollback_to_savepoint().await?)
    }

    pub async fn close(&mut self) {
        self.forget();
        self.is_open_without_store = false;
        self.sql.close().await;
    }

    async fn emit(&mut self, effect: Effect) -> CapabilityResult<()> {
        self.emit_all(vec![effect]).await
    }

    async fn emit_all(&mut self, effects: Vec<Effect>) -> CapabilityResult<()> {
        if effects.is_empty() {
            return Ok(());
        }
        let open = self.is_open();
        let waiting = match self.waiting {
            Some(waiting) => waiting,
            None => {
                let plugin = &self.invocation.plugin;
                self.capabilities.work.waiting(plugin).await?
            }
        };
        self.waiting = open.then_some(waiting);
        let count = self.pending.effects.len() + effects.len();
        require_queue_room(waiting, count)?;
        let added: usize = if open {
            effects.iter().map(Effect::size).sum()
        } else {
            0
        };
        let bytes = self.pending.bytes + added;
        if count > MAX_EFFECTS || bytes > MAX_EFFECT_BYTES {
            return Err(CapabilityError::Limit(
                "one transaction holds too much work".into(),
            ));
        }
        if !open {
            return self
                .capabilities
                .work
                .apply(&self.invocation, &effects)
                .await;
        }
        self.pending.add(effects, bytes);
        Ok(())
    }

    pub async fn publish(&mut self, name: &str, kind: &str, id: &str) -> CapabilityResult<()> {
        let effect = self
            .capabilities
            .work
            .event(&self.invocation, name, (kind, id))
            .await?;
        self.emit(effect).await
    }

    pub async fn enqueue(&mut self, job: NewJob) -> CapabilityResult<()> {
        let effect = self.capabilities.work.job(&self.invocation, job).await?;
        self.emit(effect).await
    }

    pub async fn cancel(&mut self, name: &str, key: &str) -> CapabilityResult<bool> {
        let effect = work::cancelled(name, key)?;
        let was_pending = self.pending.drop_queued(name, key);
        let is_waiting = self
            .capabilities
            .work
            .is_waiting(&self.invocation, name, key)
            .await?;
        if is_waiting {
            self.emit(effect).await?;
        }
        Ok(was_pending || is_waiting)
    }

    pub async fn notify(
        &mut self,
        recipients: &[String],
        notice: &Notice,
    ) -> CapabilityResult<u32> {
        let (count, effect) = self
            .capabilities
            .notices
            .noticed(&self.invocation, recipients, notice)
            .await?;
        self.emit(effect).await?;
        Ok(count)
    }

    pub async fn withdraw(&mut self, kind: &str, id: &str) -> CapabilityResult<()> {
        self.emit(work::withdrawn(kind, id)?).await
    }

    pub async fn keep(&mut self, id: &str, call: &CallBlobs) -> CapabilityResult<()> {
        let waiting = self.pending.effects.iter().map(Effect::kept_bytes).sum();
        let effect = self
            .capabilities
            .blobs
            .keepable(&self.invocation, id, call, waiting)
            .await?;
        self.emit(effect).await
    }

    pub async fn release(&mut self, id: &str, call: &mut CallBlobs) -> CapabilityResult<()> {
        let effect = self
            .capabilities
            .blobs
            .releasable(&self.invocation, id, call)
            .await?;
        call.released(id);
        self.emit(effect).await
    }

    pub async fn set_secret(
        &mut self,
        name: &str,
        value: &str,
        host: &str,
    ) -> CapabilityResult<()> {
        let pending = self.pending.effects.len();
        let effect = self
            .capabilities
            .secrets
            .sealed(&self.invocation, (name, value, host), pending)
            .await?;
        self.emit(effect).await
    }

    pub async fn remove_secret(&mut self, name: &str) -> CapabilityResult<()> {
        self.emit(crate::secrets::removal(name)?).await
    }

    pub async fn has_secret(&mut self, name: &str) -> CapabilityResult<bool> {
        let pending = self.pending.effects.iter().rev();
        match pending.filter_map(|one| one.secret_state(name)).next() {
            Some(state) => Ok(state),
            None => self.capabilities.secrets.has(&self.invocation, name).await,
        }
    }

    pub async fn changed(&mut self, kind: &str, id: &str) -> CapabilityResult<()> {
        self.emit(changed_effect(kind, id)?).await
    }

    pub async fn tell(&mut self, name: &str, text: &str) -> CapabilityResult<()> {
        self.emit(told_effect(name, text)?).await
    }

    pub async fn changed_all(&mut self, about: &[(String, String)]) -> CapabilityResult<()> {
        let effects = about.iter().map(|(kind, id)| changed_effect(kind, id));
        self.emit_all(effects.collect::<CapabilityResult<_>>()?)
            .await
    }

    pub async fn live_document(&self, kind: &str, id: &str) -> CapabilityResult<LiveDocument> {
        self.capabilities
            .live
            .read(&self.invocation, (kind, id))
            .await
    }

    pub async fn seed_live_document(
        &self,
        kind: &str,
        id: &str,
        snapshot: &str,
    ) -> CapabilityResult<bool> {
        self.capabilities
            .live
            .seed(&self.invocation, (kind, id), snapshot)
            .await
    }

    pub async fn revert_live_document(&self, kind: &str, id: &str) -> CapabilityResult<bool> {
        self.capabilities
            .live
            .revert(&self.invocation, (kind, id))
            .await
    }

    pub async fn guard_live_room(
        &self,
        kind: &str,
        id: &str,
        guard: &RoomGuard,
    ) -> CapabilityResult<()> {
        self.capabilities
            .resources
            .guard_live_room(&self.invocation, kind, id, guard)
            .await
    }

    pub async fn clear_live_document(&self, kind: &str, id: &str) -> CapabilityResult<()> {
        self.capabilities
            .live
            .clear(&self.invocation, (kind, id))
            .await
    }

    pub async fn index(&mut self, entries: &[SearchEntry]) -> CapabilityResult<()> {
        let about: Vec<_> = entries
            .iter()
            .flat_map(|entry| entry.about.iter().cloned())
            .collect();
        self.capabilities
            .resources
            .require_seen(&self.invocation, &about)
            .await?;
        let plugin = &self.invocation.plugin;
        let effects = entries.iter().map(|entry| entry_effect(plugin, entry));
        self.emit_in_parts(effects.collect::<CapabilityResult<_>>()?)
            .await
    }

    async fn emit_in_parts(&mut self, mut effects: Vec<Effect>) -> CapabilityResult<()> {
        while !effects.is_empty() {
            let rest = effects.split_off(effects.len().min(MAX_EFFECTS));
            self.emit_all(effects).await?;
            effects = rest;
        }
        Ok(())
    }

    pub async fn find(
        &self,
        query: &str,
        about: Option<(String, String)>,
        limit: usize,
    ) -> CapabilityResult<Vec<FoundEntry>> {
        self.capabilities
            .finding
            .find(&self.invocation, query, about, limit)
            .await
    }

    pub async fn newest(
        &self,
        query: &str,
        about: Option<(String, String)>,
        after: Option<&str>,
        limit: usize,
    ) -> CapabilityResult<FoundPage> {
        self.capabilities
            .finding
            .newest(&self.invocation, query, about, after, limit)
            .await
    }

    pub async fn sift(&self, query: &str, ids: &[String]) -> CapabilityResult<Sifted> {
        let finding = &self.capabilities.finding;
        finding.sift(&self.invocation, query, ids).await
    }

    pub async fn unindex(&mut self, ids: &[String]) -> CapabilityResult<()> {
        let effects = ids.iter().map(|id| removal_effect(id));
        self.emit_in_parts(effects.collect::<CapabilityResult<_>>()?)
            .await
    }
}
