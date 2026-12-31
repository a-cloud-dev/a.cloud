use acloud_rights::Result as CapabilityResult;
use acloud_rights::resources::{
    About, ClaimedEvent, Gone, Left, Reading, Resource, Resources, Shared, Write,
};

use super::PlatformTransaction;
use super::pending::Pending;

impl PlatformTransaction {
    pub(super) async fn commit_rights(
        &mut self,
        held: Pending,
        without_store: bool,
    ) -> CapabilityResult<()> {
        let resources = &self.capabilities.resources;
        if without_store {
            let mut tx = resources.db().begin().await?;
            resources
                .write_on(&mut tx, &self.invocation, &held.rights)
                .await?;
            let work = &self.capabilities.work;
            work.apply_on(&mut tx, &self.invocation, &held.effects)
                .await?;
            return Ok(tx.commit().await?);
        }
        match resources.keep(&self.invocation, &held.rights).await {
            Ok(token) => {
                let scope = &self.invocation.scope;
                let sql = &mut self.sql;
                Ok(sql.commit_applying(&token, scope, &held.effects).await?)
            }
            Err(refused) => {
                self.sql.rollback().await?;
                Err(refused)
            }
        }
    }

    pub(crate) fn holds(&self, kind: &str, id: &str) -> bool {
        self.pending.rights.holds(kind, id)
    }

    pub async fn pend(&mut self, write: Write) -> CapabilityResult<Shared> {
        let resources = &self.capabilities.resources;
        resources
            .pend(&self.invocation, &mut self.pending.rights, write)
            .await
    }

    pub(crate) async fn pend_left(
        &mut self,
        left: Left<'_>,
        event: String,
        gone: (Resource, Gone),
    ) -> CapabilityResult<()> {
        let claim = ClaimedEvent {
            scope: self.invocation.scope.to_string(),
            event,
        };
        let resources = &self.capabilities.resources;
        resources
            .pend_left(left, claim, &mut self.pending.rights, gone)
            .await
    }

    pub fn seen(&self) -> Resources {
        self.capabilities.resources.seeing(&self.pending.rights)
    }

    pub(crate) async fn reading(&self) -> CapabilityResult<Reading> {
        let seen = self.seen();
        seen.reading(&self.invocation, About::Anything).await
    }
}
