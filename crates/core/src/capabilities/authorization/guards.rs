use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::types::Json;

use super::others::{REGISTERED, Watcher};
use super::{
    Resource, RoomRights, SHARE_ACTION, audited, check_reference, lock_resource, owned, unavailable,
};
use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::iam::plugin::{LiveRights, PluginRules, declared_kinds};

const MAX_LISTS: usize = 10;
const MAX_CHOICES: usize = 5;

const STORE: &str = "INSERT INTO plugin_live_guards (tenant, plugin_id, kind, resource_id, needs)
    VALUES ($1, $2, $3, $4, $5)
    ON CONFLICT (tenant, plugin_id, kind, resource_id) DO UPDATE SET needs = excluded.needs
    WHERE plugin_live_guards.needs IS DISTINCT FROM excluded.needs";

const FIND: &str = "SELECT needs FROM plugin_live_guards
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomRight {
    pub kind: String,
    pub id: String,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomGuard {
    pub read: Vec<Vec<RoomRight>>,
    pub write: Vec<Vec<RoomRight>>,
}

impl RoomGuard {
    fn check_shape(&self) -> CapabilityResult<()> {
        let sound = |lists: &[Vec<RoomRight>], at_least: usize| {
            (at_least..=MAX_LISTS).contains(&lists.len())
                && lists
                    .iter()
                    .all(|list| (1..=MAX_CHOICES).contains(&list.len()))
        };
        if sound(&self.read, 1) && sound(&self.write, 0) {
            return Ok(());
        }
        Err(CapabilityError::Invalid(format!(
            "a guard requires 1 to {MAX_LISTS} lists, at most {MAX_LISTS} more to write, each of 1 to {MAX_CHOICES} rights"
        )))
    }

    fn rights(&self) -> impl Iterator<Item = &RoomRight> {
        self.read.iter().chain(&self.write).flatten()
    }
}

impl Capabilities {
    async fn check_guard(
        &self,
        invocation: &Invocation,
        kind: &str,
        guard: &RoomGuard,
    ) -> CapabilityResult<()> {
        let kinds = declared_kinds(&self.db, &invocation.plugin, &invocation.digest).await?;
        let guarded = kinds
            .iter()
            .any(|found| found.kind == kind && matches!(found.live, Some(LiveRights::Word(_))));
        if !guarded {
            return Err(CapabilityError::Invalid(
                "only a kind that declares live(guarded) takes a guard".into(),
            ));
        }
        guard.check_shape()?;
        for right in guard.rights() {
            check_reference(&right.kind, &right.id)?;
            let declared = self.declared(invocation, &right.kind).await?;
            declared.require_known(&right.action)?;
        }
        Ok(())
    }

    pub async fn guard_live_room(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
        guard: &RoomGuard,
    ) -> CapabilityResult<()> {
        check_reference(kind, id)?;
        let user = self.require_user(invocation).await?;
        self.check_guard(invocation, kind, guard).await?;
        let resource = owned(invocation, kind, id);
        let standing = self.standing(&invocation.tenant, &resource, user).await?;
        let mut tx = self.db.begin().await?;
        lock_resource(&mut tx, &invocation.tenant, &resource).await?;
        if !standing.held(&mut tx, user).await?.may(SHARE_ACTION) {
            return Err(CapabilityError::Denied);
        }
        for right in guard.rights() {
            let registered: bool = sqlx::query_scalar(REGISTERED)
                .bind(&invocation.tenant)
                .bind(&invocation.plugin)
                .bind(&right.kind)
                .bind(&right.id)
                .fetch_one(&mut *tx)
                .await?;
            if !registered {
                return Err(CapabilityError::NotFound);
            }
        }
        sqlx::query(STORE)
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(kind)
            .bind(id)
            .bind(Json(guard))
            .execute(&mut *tx)
            .await?;
        let details = json!({"kind": kind, "id": id});
        audited(tx, invocation, user, "component.guard", details).await
    }

    pub(super) async fn live_guard(
        &self,
        watcher: Watcher<'_>,
        kind: &str,
        id: &str,
    ) -> CapabilityResult<Option<RoomGuard>> {
        let found: Option<Json<RoomGuard>> = sqlx::query_scalar(FIND)
            .bind(watcher.tenant)
            .bind(watcher.plugin)
            .bind(kind)
            .bind(id)
            .fetch_optional(&self.db)
            .await?;
        Ok(found.map(|Json(guard)| guard))
    }

    async fn holds_one(
        &self,
        watcher: Watcher<'_>,
        rules: &PluginRules,
        choices: &[RoomRight],
    ) -> CapabilityResult<bool> {
        for right in choices {
            let resource = Resource {
                owner: watcher.plugin.to_owned(),
                kind: right.kind.clone(),
                id: right.id.clone(),
            };
            let found = self
                .people_on(watcher.tenant, &resource, &[watcher.user], None)
                .await?;
            if found
                .iter()
                .any(|person| person.may(rules, &resource, &right.action))
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn holds_all(
        &self,
        watcher: Watcher<'_>,
        rules: &PluginRules,
        lists: &[Vec<RoomRight>],
    ) -> CapabilityResult<bool> {
        for choices in lists {
            if !self.holds_one(watcher, rules, choices).await? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) async fn guarded_rights(
        &self,
        watcher: Watcher<'_>,
        guard: &RoomGuard,
    ) -> CapabilityResult<RoomRights> {
        let rules = PluginRules::load(&self.db).await.map_err(unavailable)?;
        let read = self.holds_all(watcher, &rules, &guard.read).await?;
        let write = read && self.holds_all(watcher, &rules, &guard.write).await?;
        Ok(RoomRights { read, write })
    }
}
