use acloud_rights::resources::{
    About, Change, ClaimedEvent, Gone, Left, Reading, Resource, ResourceShare, Resources, Write,
};
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};

use crate::search::indexing::forget_about;

use super::PlatformTransaction;
use super::pending::Pending;

impl PlatformTransaction {
    pub(super) async fn commit_rights(
        &mut self,
        held: Pending,
        without_store: bool,
    ) -> CapabilityResult<()> {
        let resources = &self.capabilities.resources;
        let prepared = match resources
            .require_still(&self.invocation, &held.rights)
            .await
        {
            Ok(()) if without_store => {
                let mut tx = resources.db().begin().await?;
                resources
                    .write_on(&mut tx, &self.invocation, &held.rights)
                    .await?;
                let work = &self.capabilities.work;
                work.apply_on(&mut tx, &self.invocation, &held.effects)
                    .await?;
                tx.commit().await?;
                self.forget_let_go(&held.rights).await;
                return Ok(());
            }
            Ok(()) => resources.keep(&self.invocation, &held.rights).await,
            Err(refused) => Err(refused),
        };
        match prepared {
            Ok(token) => {
                let scope = &self.invocation.scope;
                let sql = &mut self.sql;
                sql.commit_applying(&token, scope, &held.effects).await?;
                self.forget_let_go(&held.rights).await;
                Ok(())
            }
            Err(refused) => {
                if !without_store {
                    self.sql.rollback().await?;
                }
                Err(refused)
            }
        }
    }

    pub async fn pend(&mut self, write: Write) -> CapabilityResult<Option<ResourceShare>> {
        let resources = &self.capabilities.resources;
        resources
            .pend(&self.invocation, &mut self.pending.rights, write)
            .await
    }

    async fn forget_let_go(&self, rights: &Change) {
        let gone = rights
            .resources
            .iter()
            .filter(|one| one.left.is_some() && one.after.is_null());
        for touched in gone {
            let about = Resource {
                owner: self.invocation.plugin.clone(),
                kind: touched.kind.clone(),
                id: touched.id.clone(),
            };
            let mut tx = self.capabilities.begin();
            let forgot = forget_about(&mut tx, &self.invocation.tenant, &about).await;
            let kept = match forgot {
                Ok(()) => tx.commit().await.map_err(CapabilityError::from),
                Err(error) => Err(error),
            };
            if let Err(error) = kept {
                tracing::error!(%error, "search entries of an unregistered thing stay, unseen");
            }
        }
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
