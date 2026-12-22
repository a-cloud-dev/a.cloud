use sqlx::PgConnection;

use super::Resource;
use crate::capabilities::{Capabilities, CapabilityResult};
use crate::iam::plugin::{Granted, Key, Lookup, PluginLens, granted};

pub(super) struct Standing<'a> {
    pub tenant: &'a str,
    pub resource: &'a Resource,
    lens: PluginLens,
}

pub(super) struct Held<'a> {
    found: Option<Granted>,
    standing: &'a Standing<'a>,
}

impl Held<'_> {
    pub(super) fn may(&self, action: &str) -> bool {
        self.found.as_ref().is_some_and(|found| {
            let key = Key {
                number: found.number,
                plugin: &self.standing.resource.owner,
                kind: &self.standing.resource.kind,
            };
            self.standing.lens.permits(key, action, found.has(action))
        })
    }

    pub(super) fn is_owner(&self) -> bool {
        self.found.as_ref().is_some_and(|found| found.is_owner)
    }
}

impl<'a> Standing<'a> {
    pub(super) async fn held(
        &'a self,
        connection: &mut PgConnection,
        user: i64,
    ) -> CapabilityResult<Held<'a>> {
        let lookup = Lookup {
            tenant: self.tenant,
            plugin: &self.resource.owner,
            kind: &self.resource.kind,
            id: &self.resource.id,
        };
        Ok(Held {
            found: granted(connection, &lookup, user).await?,
            standing: self,
        })
    }
}

impl Capabilities {
    pub(super) async fn standing<'a>(
        &self,
        tenant: &'a str,
        resource: &'a Resource,
        user: i64,
    ) -> CapabilityResult<Standing<'a>> {
        let lens = PluginLens::load(&self.db, user)
            .await
            .map_err(super::unavailable)?;
        Ok(Standing {
            tenant,
            resource,
            lens,
        })
    }
}
