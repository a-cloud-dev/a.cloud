use acloud_rights::Result as CapabilityResult;
use acloud_rights::resources::{ResourceShare, Write};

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
                return Ok(tx.commit().await?);
            }
            Ok(()) => resources.keep(&self.invocation, &held.rights).await,
            Err(refused) => Err(refused),
        };
        match prepared {
            Ok(token) => {
                let scope = &self.invocation.scope;
                let sql = &mut self.sql;
                Ok(sql.commit_applying(&token, scope, &held.effects).await?)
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
}
