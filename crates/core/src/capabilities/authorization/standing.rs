use super::Resources;
use sqlx::PgConnection;

use super::{Resource, SHARE_ACTION};
use crate::capabilities::{CapabilityResult, Invocation};
use crate::iam::plugin::{Granted, Key, Lookup, PluginKind, PluginLens, granted, kind_of};

pub(super) struct Standing<'a> {
    pub tenant: &'a str,
    pub resource: &'a Resource,
    digest: Option<&'a str>,
    lens: PluginLens,
}

pub(super) struct Held<'a> {
    found: Option<Granted>,
    kind: Option<PluginKind>,
    standing: &'a Standing<'a>,
}

impl Held<'_> {
    pub(super) fn may(&self, action: &str) -> bool {
        let (Some(found), Some(kind)) = (&self.found, &self.kind) else {
            return false;
        };
        let key = Key {
            number: found.number,
            plugin: &self.standing.resource.owner,
            kind: &self.standing.resource.kind,
        };
        self.standing.lens.holds(key, kind.shows(), found, action)
    }

    pub(super) fn may_all(&self, actions: impl IntoIterator<Item = impl AsRef<str>>) -> bool {
        let is_declared = |action: &str| {
            let known = self.kind.iter().flat_map(|kind| &kind.actions);
            known.into_iter().any(|one| one == action)
        };
        actions
            .into_iter()
            .all(|action| !is_declared(action.as_ref()) || self.may(action.as_ref()))
    }

    pub(super) fn may_manage(&self) -> bool {
        let Some(kind) = &self.kind else {
            return false;
        };
        if kind.actions.iter().any(|action| action == SHARE_ACTION) {
            return self.may(SHARE_ACTION);
        }
        self.is_owner() && kind.sees.as_deref().is_some_and(|sees| self.may(sees))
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
            digest: self.digest,
        };
        let found = granted(connection, &lookup, user).await?;
        let declared = found.as_ref().and_then(|found| found.declared.as_ref());
        Ok(Held {
            kind: kind_of(&self.resource.owner, declared),
            found,
            standing: self,
        })
    }
}

impl Resources {
    pub(super) async fn standing<'a>(
        &self,
        invocation: &'a Invocation,
        resource: &'a Resource,
        user: i64,
    ) -> CapabilityResult<Standing<'a>> {
        let lens = PluginLens::load(&mut *self.db.acquire().await?, user)
            .await
            .map_err(super::unavailable)?;
        let own = resource.owner == invocation.plugin;
        Ok(Standing {
            tenant: &invocation.tenant,
            resource,
            digest: own.then_some(invocation.digest.as_str()),
            lens,
        })
    }
}
