use std::collections::HashMap;

use acloud_base::secret::unix_now;
use acloud_people::gone::{Receiver, receiver};
use serde_json::json;
use sqlx::PgConnection;

use super::decisions::{reopen, set_decision};
use super::kept::{DECIDED, Decision};
use super::managed::Managed;
use super::members::NewShare;
use super::ownership::{delete, move_owner};
use super::{Grantee, Resource, ResourceShare, ShareRow, check_reference};
use crate::audit::record;
use crate::lens::Shown;
use crate::{Call, Error, Result};

const THINGS: &str = concat!(
    "SELECT r.number, r.kind, r.resource_id, NOT r.shared AS is_owned
    FROM plugin_resources_left l JOIN plugin_resources r USING (number)
    WHERE l.person = $1 AND r.tenant = $2 AND r.plugin_id = $3 AND r.number > $4
      AND r.owner_id IS NULL
      AND NOT EXISTS (SELECT 1 FROM plugin_resources_kept k
                      WHERE k.number = r.number AND k.decided IS DISTINCT FROM 'given')
      AND NOT (r.shared AND ",
    include_str!("../../sql/is_managed.sql"),
    ") ORDER BY r.number LIMIT $5"
);
const SHARES: &str = "SELECT r.number, s.id, s.user_id, s.group_id, s.everyone, s.actions
    FROM plugin_resources r
    JOIN plugin_resource_shares s USING (tenant, plugin_id, kind, resource_id)
    WHERE r.number = ANY($1) ORDER BY s.id";
const LOCK: &str = "SELECT r.number, r.shared FROM plugin_resources r
    WHERE r.tenant = $1 AND r.plugin_id = $2 AND r.kind = $3 AND r.resource_id = $4
      AND r.owner_id IS NULL
      AND EXISTS (SELECT 1 FROM plugin_resources_left l
                  WHERE l.number = r.number AND l.person = $5)
    FOR UPDATE OF r";
const LOCK_NUMBER: &str = "SELECT tenant, plugin_id, kind, resource_id, shared, owner_id,
        (SELECT bool_and(was_alone) FROM plugin_resources_left l WHERE l.number = r.number)
            AS was_alone,
        EXISTS (SELECT 1 FROM plugin_resource_shares s
            WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
                  = (r.tenant, r.plugin_id, r.kind, r.resource_id)) AS is_shared_out,
        ARRAY(SELECT g.to_user FROM plugin_resources_left l JOIN people_gone g USING (person)
              WHERE l.number = r.number AND g.to_user IS NOT NULL ORDER BY g.gone_at DESC)
            AS receivers,
        EXISTS (SELECT 1 FROM plugin_resources_kept k
                WHERE k.number = r.number AND k.decided = 'given') AS is_handed_over
    FROM plugin_resources r WHERE number = $1 FOR UPDATE OF r";
const IS_MANAGED: &str = concat!(
    "SELECT ",
    include_str!("../../sql/is_managed.sql"),
    " FROM plugin_resources r WHERE r.number = $1"
);
const IS_SHARED_OUT: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resource_shares s
    JOIN plugin_resources r USING (tenant, plugin_id, kind, resource_id) WHERE r.number = $1)";
const MAY_SHARE_IT: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resource_shares s
    JOIN plugin_resources r USING (tenant, plugin_id, kind, resource_id)
    WHERE r.number = $1 AND 'share' = ANY (s.actions) AND (s.user_id = $2
        OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $2)))";
const IS_HERE: &str =
    "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND NOT is_disabled AND NOT is_team)";
const SETTLED: &str = "WITH kept AS (DELETE FROM plugin_resources_kept WHERE number = $1)
    DELETE FROM plugin_resources_left WHERE number = $1";
const IS_DECIDED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resources_kept
    WHERE number = $1 AND decided = 'delete')";
const HOLD: &str = "UPDATE plugin_resources_left l SET is_held = true FROM plugin_resources r
    WHERE r.number = l.number AND l.person = $1
      AND (r.tenant, r.plugin_id, r.kind, r.resource_id) = ($2, $3, $4, $5)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thing {
    pub kind: String,
    pub id: String,
    pub is_owned: bool,
    pub shares: Vec<ResourceShare>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThingPage {
    pub things: Vec<Thing>,
    pub next: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settled {
    Cleared { tenant: String, resource: Resource },
    Given,
    Open,
    Waiting,
}

#[derive(sqlx::FromRow)]
struct LeftRow {
    number: i64,
    kind: String,
    resource_id: String,
    is_owned: bool,
}

#[derive(sqlx::FromRow)]
struct LeftShare {
    number: i64,
    #[sqlx(flatten)]
    share: ShareRow,
}

#[derive(sqlx::FromRow)]
struct Locked {
    tenant: String,
    plugin_id: String,
    kind: String,
    resource_id: String,
    shared: bool,
    owner_id: Option<i64>,
    was_alone: Option<bool>,
    is_shared_out: bool,
    receivers: Vec<i64>,
    is_handed_over: bool,
}

#[derive(Clone, Copy)]
pub struct Left<'a> {
    pub by: &'a Call,
    pub person: i64,
}

struct Place<'a> {
    number: i64,
    tenant: &'a str,
    resource: &'a Resource,
    is_shared: bool,
}

async fn is_managed(conn: &mut PgConnection, number: i64) -> Result<bool> {
    Ok(sqlx::query_scalar(IS_MANAGED)
        .bind(number)
        .fetch_one(conn)
        .await?)
}

pub(super) async fn is_here(conn: &mut PgConnection, person: i64) -> Result<bool> {
    Ok(sqlx::query_scalar(IS_HERE)
        .bind(person)
        .fetch_one(conn)
        .await?)
}

impl Place<'_> {
    async fn actions(&self, conn: &mut PgConnection) -> Result<Option<Vec<String>>> {
        let shown = Shown {
            tenant: self.tenant,
            plugin: &self.resource.owner,
            kind: &self.resource.kind,
            digest: None,
        };
        Ok(shown.declared(conn).await?.map(|kind| kind.actions))
    }

    async fn give(&self, conn: &mut PgConnection, to: i64) -> Result<()> {
        if !self.is_shared {
            return move_owner(conn, self.tenant, self.resource, to).await;
        }
        let actions = self.actions(&mut *conn).await?.ok_or(Error::Unavailable)?;
        let share = NewShare {
            tenant: self.tenant,
            resource: self.resource,
            grantee: Grantee::User(to),
            actions: &actions,
            user: None,
        };
        share.upsert(conn).await?;
        let managed = Managed {
            tenant: self.tenant,
            resource: self.resource,
            digest: None,
            counts_disabled: false,
        };
        match managed
            .has_manager(conn)
            .await
            .map_err(super::unavailable)?
        {
            true => Ok(()),
            false => Err(Error::Conflict("a rule keeps this person from it".into())),
        }
    }

    async fn note(&self, conn: &mut PgConnection, action: &str, owner: Option<i64>) -> Result<()> {
        let details = json!({"tenant": self.tenant, "kind": self.resource.kind,
            "id": self.resource.id, "owner": owner,
            "reason": "the person it belonged to is gone"});
        Ok(record(conn, None, action, &self.resource.owner, details).await?)
    }

    async fn hand_on(&self, conn: &mut PgConnection, to: Option<i64>) -> Result<Settled> {
        let Some(to) = to else {
            reopen(conn, self.number, Some(unix_now())).await?;
            self.note(conn, "component.leave", None).await?;
            return Ok(Settled::Open);
        };
        self.give(conn, to).await?;
        set_decision(conn, self.number, (Decision::Given, Some(to))).await?;
        self.note(conn, "component.transfer", Some(to)).await?;
        Ok(Settled::Given)
    }

    async fn settled(&self, conn: &mut PgConnection) -> Result<()> {
        sqlx::query(SETTLED).bind(self.number).execute(conn).await?;
        Ok(())
    }
}

impl Left<'_> {
    pub async fn things(
        self,
        conn: &mut PgConnection,
        after: i64,
        limit: usize,
    ) -> Result<ThingPage> {
        let one_more = i64::try_from(limit + 1).unwrap_or(i64::MAX);
        let mut rows: Vec<LeftRow> = sqlx::query_as(THINGS)
            .bind(self.person)
            .bind(&self.by.tenant)
            .bind(&self.by.plugin)
            .bind(after)
            .bind(one_more)
            .fetch_all(&mut *conn)
            .await?;
        let has_more = rows.len() > limit;
        rows.truncate(limit);
        let numbers: Vec<i64> = rows.iter().map(|row| row.number).collect();
        let shares: Vec<LeftShare> = sqlx::query_as(SHARES)
            .bind(&numbers)
            .fetch_all(conn)
            .await?;
        let mut of: HashMap<i64, Vec<ResourceShare>> = HashMap::new();
        for found in shares {
            of.entry(found.number)
                .or_default()
                .extend(found.share.share());
        }
        Ok(ThingPage {
            next: numbers.last().copied().filter(|_| has_more),
            things: rows
                .into_iter()
                .map(|row| Thing {
                    kind: row.kind,
                    id: row.resource_id,
                    is_owned: row.is_owned,
                    shares: of.remove(&row.number).unwrap_or_default(),
                })
                .collect(),
        })
    }

    async fn place<'a>(self, conn: &mut PgConnection, resource: &'a Resource) -> Result<Place<'a>>
    where
        Self: 'a,
    {
        check_reference(&resource.kind, &resource.id)?;
        let found: Option<(i64, bool)> = sqlx::query_as(LOCK)
            .bind(&self.by.tenant)
            .bind(&resource.owner)
            .bind(&resource.kind)
            .bind(&resource.id)
            .bind(self.person)
            .fetch_optional(&mut *conn)
            .await?;
        let (number, is_shared) = found.ok_or(Error::NotFound)?;
        let is_decided: bool = sqlx::query_scalar(IS_DECIDED)
            .bind(number)
            .fetch_one(&mut *conn)
            .await?;
        if is_decided {
            return Err(Error::Conflict(DECIDED.into()));
        }
        if is_shared && is_managed(conn, number).await? {
            return Err(Error::Conflict("somebody else manages it".into()));
        }
        Ok(Place {
            number,
            tenant: &self.by.tenant,
            resource,
            is_shared,
        })
    }

    pub async fn hand_over(
        self,
        conn: &mut PgConnection,
        resource: &Resource,
        to: i64,
    ) -> Result<()> {
        let place = self.place(conn, resource).await?;
        let is_chosen = receiver(conn, self.person).await? == Receiver::Person(to);
        let may_share_it: bool = sqlx::query_scalar(MAY_SHARE_IT)
            .bind(place.number)
            .bind(to)
            .fetch_one(&mut *conn)
            .await?;
        if !(is_chosen || may_share_it) || !is_here(conn, to).await? {
            return Err(Error::Denied);
        }
        place.give(conn, to).await?;
        place.note(conn, "component.transfer", Some(to)).await?;
        place.settled(conn).await
    }

    async fn alone<'a>(self, conn: &mut PgConnection, resource: &'a Resource) -> Result<Place<'a>>
    where
        Self: 'a,
    {
        let place = self.place(conn, resource).await?;
        let is_shared_out: bool = sqlx::query_scalar(IS_SHARED_OUT)
            .bind(place.number)
            .fetch_one(&mut *conn)
            .await?;
        if is_shared_out {
            return Err(Error::Conflict("others still have it".into()));
        }
        Ok(place)
    }

    pub(super) async fn nobodys(self, conn: &mut PgConnection, resource: &Resource) -> Result<i64> {
        Ok(self.alone(conn, resource).await?.number)
    }

    pub async fn hold_back(self, conn: &mut PgConnection, resource: &Resource) -> Result<()> {
        sqlx::query(HOLD)
            .bind(self.person)
            .bind(&self.by.tenant)
            .bind(&resource.owner)
            .bind(&resource.kind)
            .bind(&resource.id)
            .execute(conn)
            .await?;
        Ok(())
    }

    pub async fn let_go(self, conn: &mut PgConnection, resource: &Resource) -> Result<()> {
        let place = self.alone(conn, resource).await?;
        delete(conn, place.tenant, resource).await?;
        place.note(conn, "component.unregister", None).await
    }
}

pub async fn settle(conn: &mut PgConnection, number: i64, may_give: bool) -> Result<Settled> {
    let found: Option<Locked> = sqlx::query_as(LOCK_NUMBER)
        .bind(number)
        .fetch_optional(&mut *conn)
        .await?;
    let Some(found) = found else {
        return Ok(Settled::Open);
    };
    let resource = Resource {
        owner: found.plugin_id,
        kind: found.kind,
        id: found.resource_id,
    };
    let place = Place {
        number,
        tenant: &found.tenant,
        resource: &resource,
        is_shared: found.shared,
    };
    let is_settled = found.owner_id.is_some() || is_managed(conn, number).await? && found.shared;
    let receiver = match found.receivers.first() {
        Some(to) if may_give && is_here(conn, *to).await? => Some(*to),
        _ => None,
    };
    if found.is_handed_over && !is_settled && !found.is_shared_out {
        return place.hand_on(conn, receiver).await;
    }
    if !is_settled && !found.is_shared_out && (!found.shared || found.was_alone == Some(true)) {
        delete(conn, place.tenant, &resource).await?;
        place.note(conn, "component.unregister", None).await?;
        return Ok(Settled::Cleared {
            tenant: found.tenant,
            resource,
        });
    }
    let outcome = match receiver {
        Some(to) if !is_settled => {
            if found.shared && place.actions(conn).await?.is_none() {
                return Ok(Settled::Waiting);
            }
            place.give(conn, to).await?;
            place.note(conn, "component.transfer", Some(to)).await?;
            Settled::Given
        }
        _ => Settled::Open,
    };
    place.settled(conn).await?;
    Ok(outcome)
}
