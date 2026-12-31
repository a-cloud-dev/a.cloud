use serde_json::json;
use sqlx::PgConnection;

use super::delegation::{Change, require_manager_left, require_may_change};
use super::members::{MAX_SHARES_PER_RESOURCE, NewShare};
use super::{
    About, Asker, Grantee, Member, Noted, Resource, ResourceShare, Resources, check_reference,
    noted, owned, require_named,
};
use crate::{Call, Error, Result};

#[derive(sqlx::FromRow)]
pub(super) struct ShareRow {
    id: i64,
    user_id: Option<i64>,
    group_id: Option<i64>,
    everyone: bool,
    actions: Vec<String>,
}

impl ShareRow {
    pub(super) fn share(self) -> Option<ResourceShare> {
        Some(ResourceShare {
            id: self.id,
            grantee: Grantee::from_columns(self.user_id, self.group_id, self.everyone)?,
            actions: self.actions,
        })
    }
}

impl Resources {
    pub async fn share(
        &self,
        invocation: &Call,
        kind: &str,
        id: &str,
        grantee: Grantee,
        actions: &[String],
    ) -> Result<ResourceShare> {
        let asker = self.asker(invocation).await?;
        let mut tx = self.db.begin().await?;
        let (shared, done) = self
            .share_on(&mut tx, invocation, asker, (kind, id), (grantee, actions))
            .await?;
        noted(&mut tx, invocation, done).await?;
        tx.commit().await?;
        Ok(shared)
    }

    pub async fn share_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        asker: Asker,
        (kind, id): (&str, &str),
        (grantee, actions): (Grantee, &[String]),
    ) -> Result<(ResourceShare, Noted)> {
        check_reference(kind, id)?;
        let user = asker.person;
        self.declared(connection, invocation, kind)
            .await?
            .require(kind, actions)?;
        let resource = owned(invocation, kind, id);
        let standing = self
            .standing(connection, invocation, &resource, user)
            .await?;
        let change = Change {
            user,
            grantee,
            wanted: actions,
        };
        let shared = require_may_change(connection, &standing, &change).await?;
        require_named(connection, (asker, invocation), grantee).await?;
        let new = NewShare {
            tenant: &invocation.tenant,
            resource: &resource,
            grantee,
            actions,
            user: Some(user),
        };
        let share = new.write(connection).await?;
        if shared {
            require_manager_left(connection, invocation, &resource).await?;
        }
        let details = json!({"kind": kind, "id": id, "share": share.id, "actions": actions});
        let done = Noted {
            user: Some(user),
            action: "component.share",
            details,
        };
        Ok((share, done))
    }

    pub async fn share_many(
        &self,
        invocation: &Call,
        kind: &str,
        id: &str,
        members: &[Member],
    ) -> Result<Vec<ResourceShare>> {
        let asker = self.asker(invocation).await?;
        let mut tx = self.db.begin().await?;
        let (shared, done) = self
            .share_many_on(&mut tx, invocation, asker, (kind, id), members)
            .await?;
        for one in done {
            noted(&mut tx, invocation, one).await?;
        }
        tx.commit().await?;
        Ok(shared)
    }

    pub async fn share_many_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        asker: Asker,
        (kind, id): (&str, &str),
        members: &[Member],
    ) -> Result<(Vec<ResourceShare>, Vec<Noted>)> {
        let limit = usize::try_from(MAX_SHARES_PER_RESOURCE).unwrap_or(usize::MAX);
        if members.len() > limit {
            return Err(Error::Limit("too many shares".into()));
        }
        let mut shared = Vec::with_capacity(members.len());
        let mut done = Vec::with_capacity(members.len());
        for member in members {
            let to = (member.grantee, member.actions.as_slice());
            let (share, note) = self
                .share_on(connection, invocation, asker, (kind, id), to)
                .await?;
            shared.push(share);
            done.push(note);
        }
        Ok((shared, done))
    }

    pub async fn shares(
        &self,
        invocation: &Call,
        kind: &str,
        id: &str,
    ) -> Result<Vec<ResourceShare>> {
        let user = self.rights.person(invocation).await?;
        let about = About::One {
            owner: &invocation.plugin,
            kind,
            id,
        };
        let mut connection = self.reading(invocation, about).await?;
        self.shares_on(&mut connection, invocation, user, (kind, id))
            .await
    }

    pub async fn shares_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        user: i64,
        (kind, id): (&str, &str),
    ) -> Result<Vec<ResourceShare>> {
        check_reference(kind, id)?;
        let resource = owned(invocation, kind, id);
        let standing = self
            .standing(connection, invocation, &resource, user)
            .await?;
        if !standing.held(connection, user).await?.may_manage() {
            return Err(Error::Denied);
        }
        let rows: Vec<ShareRow> = sqlx::query_as(
            "SELECT id, user_id, group_id, everyone, actions FROM plugin_resource_shares
             WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4
             ORDER BY id",
        )
        .bind(&invocation.tenant)
        .bind(&resource.owner)
        .bind(kind)
        .bind(id)
        .fetch_all(connection)
        .await?;
        Ok(rows.into_iter().filter_map(ShareRow::share).collect())
    }

    pub async fn revoke_share(&self, invocation: &Call, share: i64) -> Result<()> {
        let user = self.rights.person(invocation).await?;
        let mut tx = self.db.begin().await?;
        let done = self
            .revoke_share_on(&mut tx, invocation, user, share)
            .await?;
        noted(&mut tx, invocation, done).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn revoke_share_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        user: i64,
        share: i64,
    ) -> Result<Noted> {
        let (resource, grantee) = find_share(connection, invocation, share).await?;
        let standing = self
            .standing(connection, invocation, &resource, user)
            .await?;
        let change = Change {
            user,
            grantee,
            wanted: &[],
        };
        let shared = require_may_change(connection, &standing, &change).await?;
        sqlx::query("DELETE FROM plugin_resource_shares WHERE id = $1")
            .bind(share)
            .execute(&mut *connection)
            .await?;
        if shared {
            require_manager_left(connection, invocation, &resource).await?;
        }
        let details = json!({"kind": resource.kind, "id": resource.id, "share": share});
        Ok(Noted {
            user: Some(user),
            action: "component.unshare",
            details,
        })
    }
}

#[derive(sqlx::FromRow)]
struct FoundShare {
    kind: String,
    resource_id: String,
    user_id: Option<i64>,
    group_id: Option<i64>,
    everyone: bool,
}

pub(super) async fn find_share(
    connection: &mut PgConnection,
    invocation: &Call,
    share: i64,
) -> Result<(Resource, Grantee)> {
    let found: Option<FoundShare> = sqlx::query_as(
        "SELECT kind, resource_id, user_id, group_id, everyone FROM plugin_resource_shares
         WHERE id = $1 AND tenant = $2 AND plugin_id = $3",
    )
    .bind(share)
    .bind(&invocation.tenant)
    .bind(&invocation.plugin)
    .fetch_optional(connection)
    .await?;
    let found = found.ok_or(Error::Denied)?;
    let grantee = Grantee::from_columns(found.user_id, found.group_id, found.everyone)
        .ok_or(Error::Denied)?;
    Ok((owned(invocation, &found.kind, &found.resource_id), grantee))
}
