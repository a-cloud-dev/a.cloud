use super::Resources;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Json;

use super::others::REGISTERED;
use super::{Noted, check_reference, lock_resource, noted, owned};
use crate::lens::{LiveRights, declared_kinds};
use crate::{Call, Error, Result};

const MAX_LISTS: usize = 10;
const MAX_CHOICES: usize = 5;

const STORE: &str = "INSERT INTO plugin_live_guards (tenant, plugin_id, kind, resource_id, needs)
    VALUES ($1, $2, $3, $4, $5)
    ON CONFLICT (tenant, plugin_id, kind, resource_id) DO UPDATE SET needs = excluded.needs
    WHERE plugin_live_guards.needs IS DISTINCT FROM excluded.needs";

const FIND: &str = "SELECT a.place, g.needs
    FROM unnest($1::text[], $2::text[], $3::text[], $4::text[])
        WITH ORDINALITY AS a (tenant, plugin_id, kind, resource_id, place)
    JOIN plugin_live_guards g USING (tenant, plugin_id, kind, resource_id)";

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
    fn check_shape(&self) -> Result<()> {
        let sound = |lists: &[Vec<RoomRight>], at_least: usize| {
            (at_least..=MAX_LISTS).contains(&lists.len())
                && lists
                    .iter()
                    .all(|list| (1..=MAX_CHOICES).contains(&list.len()))
        };
        if sound(&self.read, 1) && sound(&self.write, 0) {
            return Ok(());
        }
        Err(Error::Invalid(format!(
            "a guard requires 1 to {MAX_LISTS} lists, at most {MAX_LISTS} more to write, each of 1 to {MAX_CHOICES} rights"
        )))
    }

    pub fn rights(&self) -> impl Iterator<Item = &RoomRight> {
        self.read.iter().chain(&self.write).flatten()
    }
}

impl Resources {
    pub(super) async fn check_guard(
        &self,
        invocation: &Call,
        kind: &str,
        guard: &RoomGuard,
    ) -> Result<()> {
        let kinds = declared_kinds(
            &mut *self.db.acquire().await?,
            &invocation.plugin,
            &invocation.digest,
        )
        .await?;
        let guarded = kinds
            .iter()
            .any(|found| found.kind == kind && matches!(found.live, Some(LiveRights::Word(_))));
        if !guarded {
            return Err(Error::Invalid(
                "only a kind that declares live(guarded) takes a guard".into(),
            ));
        }
        guard.check_shape()?;
        for right in guard.rights() {
            check_reference(&right.kind, &right.id)?;
            let declared = {
                let mut connection = self.db.acquire().await?;
                self.declared(&mut connection, invocation, &right.kind)
                    .await?
            };
            declared.require_known(&right.action)?;
        }
        Ok(())
    }

    pub async fn guard_live_room(
        &self,
        invocation: &Call,
        kind: &str,
        id: &str,
        guard: &RoomGuard,
    ) -> Result<()> {
        check_reference(kind, id)?;
        let user = self.rights.person(invocation).await?;
        self.check_guard(invocation, kind, guard).await?;
        let mut tx = self.db.begin().await?;
        let done = self
            .guard_on(&mut tx, invocation, user, (kind, id), guard)
            .await?;
        noted(&mut tx, invocation, done).await?;
        tx.commit().await?;
        Ok(())
    }

    pub(super) async fn guard_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        user: i64,
        (kind, id): (&str, &str),
        guard: &RoomGuard,
    ) -> Result<Noted> {
        let resource = owned(invocation, kind, id);
        let standing = self
            .standing(connection, invocation, &resource, user)
            .await?;
        lock_resource(connection, &invocation.tenant, &resource).await?;
        if !standing.held(connection, user).await?.may_manage() {
            return Err(Error::Denied);
        }
        for right in guard.rights() {
            let registered: bool = sqlx::query_scalar(REGISTERED)
                .bind(&invocation.tenant)
                .bind(&invocation.plugin)
                .bind(&right.kind)
                .bind(&right.id)
                .fetch_one(&mut *connection)
                .await?;
            if !registered {
                return Err(Error::NotFound);
            }
        }
        sqlx::query(STORE)
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(kind)
            .bind(id)
            .bind(Json(guard))
            .execute(connection)
            .await?;
        let details = json!({"kind": kind, "id": id});
        Ok(Noted {
            user: Some(user),
            action: "component.guard",
            details,
        })
    }
}

pub type RoomKey<'a> = (&'a str, &'a str, &'a str, &'a str);

pub async fn guards_of<'a>(
    conn: &mut PgConnection,
    rooms: &[RoomKey<'a>],
) -> std::result::Result<HashMap<RoomKey<'a>, RoomGuard>, sqlx::Error> {
    if rooms.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(i64, Json<RoomGuard>)> = sqlx::query_as(FIND)
        .bind(rooms.iter().map(|room| room.0).collect::<Vec<_>>())
        .bind(rooms.iter().map(|room| room.1).collect::<Vec<_>>())
        .bind(rooms.iter().map(|room| room.2).collect::<Vec<_>>())
        .bind(rooms.iter().map(|room| room.3).collect::<Vec<_>>())
        .fetch_all(conn)
        .await?;
    let at = |place: i64| rooms.get(usize::try_from(place - 1).ok()?);
    Ok(rows
        .into_iter()
        .filter_map(|(place, Json(guard))| Some((*at(place)?, guard)))
        .collect())
}
