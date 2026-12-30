use serde_json::json;
use sqlx::{PgConnection, Postgres, Transaction};

use super::decisions::lock_kept;
use super::managed::Managed;
use super::members::NewShare;
use super::ownership::move_owner;
use super::{Grantee, Resource};
use crate::AppRights;
use crate::audit::record_by;
use acloud_base::{Error, Result};
use acloud_people::rules::Principal;
use acloud_people::{Administrator, By};

const LOCK: &str = "SELECT tenant, plugin_id, kind, resource_id, shared
    FROM plugin_resources WHERE number = $1 FOR UPDATE";
const LACKS_A_MANAGER: &str = concat!(
    "SELECT ",
    include_str!("../../sql/lacks_a_manager.sql"),
    " FROM plugin_resources r WHERE r.number = $1"
);

const ONE_PERSON: &str = "this belongs to one person, name a person";
const IS_SELF: &str = "SELECT coalesce($2 = $1, false)
    OR EXISTS (SELECT 1 FROM group_members WHERE group_id = $3 AND user_id = $1)";

struct Unmanaged {
    tenant: String,
    resource: Resource,
    is_shared: bool,
}

fn refused(reason: &str) -> Error {
    Error::invalid("manager", reason)
}

async fn lock_unmanaged(connection: &mut PgConnection, number: i64) -> Result<Unmanaged> {
    let found: Option<(String, String, String, String, bool)> = sqlx::query_as(LOCK)
        .bind(number)
        .fetch_optional(&mut *connection)
        .await?;
    let (tenant, owner, kind, id, is_shared) = found.ok_or(Error::NotFound)?;
    let resource = Resource { owner, kind, id };
    let held = Managed {
        tenant: &tenant,
        resource: &resource,
        digest: None,
        counts_disabled: true,
    };
    let is_lacking: bool = sqlx::query_scalar(LACKS_A_MANAGER)
        .bind(number)
        .fetch_one(&mut *connection)
        .await?;
    if !is_lacking || is_shared && held.has_manager(connection).await? {
        return Err(refused(
            "only a resource that nobody can manage gets a new manager",
        ));
    }
    Ok(Unmanaged {
        tenant,
        resource,
        is_shared,
    })
}

async fn require_somebody_else(
    connection: &mut PgConnection,
    actor: i64,
    grantee: Grantee,
) -> Result<()> {
    let (user, group, _) = grantee.columns();
    let is_self: bool = sqlx::query_scalar(IS_SELF)
        .bind(actor)
        .bind(user)
        .bind(group)
        .fetch_one(connection)
        .await?;
    if is_self {
        Err(refused("name somebody else, not yourself or your group"))
    } else {
        Ok(())
    }
}

async fn appoint(
    (mut tx, administrator): (Transaction<'_, Postgres>, Administrator<'_>),
    found: &Unmanaged,
    share: NewShare<'_>,
) -> Result<()> {
    if found.is_shared {
        share
            .upsert(&mut tx)
            .await
            .map_err(|error| match error.as_database_error() {
                Some(failure) if failure.is_foreign_key_violation() => {
                    refused("the user or group does not exist")
                }
                _ => Error::from(error),
            })?;
    } else {
        let Grantee::User(person) = share.grantee else {
            return Err(refused(ONE_PERSON));
        };
        move_owner(&mut tx, &found.tenant, &found.resource, person)
            .await
            .map_err(|_| refused("name an active account"))?;
    }
    let managed = Managed {
        tenant: &found.tenant,
        resource: &found.resource,
        digest: None,
        counts_disabled: false,
    };
    if found.is_shared && !managed.has_manager(&mut tx).await? {
        return Err(refused("name an active account or a group with one"));
    }
    let (user, group, _) = share.grantee.columns();
    let details = json!({"tenant": found.tenant, "kind": found.resource.kind,
        "id": found.resource.id, "user": user, "group": group});
    record_by(
        &mut tx,
        administrator,
        "iam.plugin_resource.manager",
        &found.resource.owner,
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

impl AppRights {
    pub async fn name_plugin_manager(
        &self,
        by: &By<'_>,
        number: i64,
        manager: Principal,
    ) -> Result<()> {
        let (actor, _) = self.iam.manager(by).await?;
        let grantee = match manager {
            Principal::User(id) => Grantee::User(id),
            Principal::Group(id) => Grantee::Group(id),
        };
        let kinds = self.plugin_kinds().await?;
        let (mut tx, administrator) = by.begin_administering(&self.db).await?;
        if let Some(waiting) = lock_kept(&mut tx, number).await? {
            require_somebody_else(&mut tx, actor, grantee).await?;
            let Grantee::User(person) = grantee else {
                return Err(refused(ONE_PERSON));
            };
            waiting.give(&mut tx, administrator, person).await?;
            return Ok(tx.commit().await?);
        }
        let found = lock_unmanaged(&mut tx, number).await?;
        require_somebody_else(&mut tx, actor, grantee).await?;
        let actions = kinds
            .into_iter()
            .find(|known| known.plugin == found.resource.owner && known.kind == found.resource.kind)
            .map(|known| known.actions)
            .ok_or_else(|| refused("the plugin of this resource is not active"))?;
        let share = NewShare {
            tenant: &found.tenant,
            resource: &found.resource,
            grantee,
            actions: &actions,
            user: Some(actor),
        };
        appoint((tx, administrator), &found, share).await
    }
}
