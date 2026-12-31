use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{PgConnection, Postgres, Transaction};

use super::sharing::find_share;
use super::{
    Asker, Grantee, Member, Noted, Resource, ResourceShare, Resources, RoomGuard, check_reference,
    owned,
};
use crate::audit::app_event;
use crate::{Call, Error, Result};

const MAX_PENDING_ROWS: usize = 500;
const OWNER: &str = "@owner";
const MANAGER: &str = "@manager";
const CHANGED: &str = "the rights changed meanwhile, try again";
const PATIENCE: &str = "SET LOCAL lock_timeout = '2s'";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Change {
    pub resources: Vec<Touched>,
    pub audit: Vec<Value>,
    pub met: Vec<i64>,
    pub directory: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Touched {
    pub kind: String,
    pub id: String,
    pub before: Value,
    pub after: Value,
    pub guard: Option<Value>,
    pub mine: Vec<String>,
}

#[derive(Debug)]
pub enum Write {
    Register {
        kind: String,
        id: String,
    },
    RegisterShared {
        kind: String,
        id: String,
        members: Vec<Member>,
    },
    Transfer {
        kind: String,
        id: String,
        owner: i64,
    },
    Unregister {
        kind: String,
        id: String,
    },
    Share {
        kind: String,
        id: String,
        grantee: Grantee,
        actions: Vec<String>,
    },
    Revoke {
        share: i64,
    },
    Guard {
        kind: String,
        id: String,
        guard: RoomGuard,
    },
}

impl Write {
    fn named(&self) -> Vec<i64> {
        let user = |grantee: &Grantee| match grantee {
            Grantee::User(person) => Some(*person),
            Grantee::Group(_) | Grantee::Everyone => None,
        };
        match self {
            Self::RegisterShared { members, .. } => members
                .iter()
                .filter_map(|member| user(&member.grantee))
                .collect(),
            Self::Share { grantee, .. } => user(grantee).into_iter().collect(),
            Self::Transfer { owner, .. } => vec![*owner],
            _ => Vec::new(),
        }
    }
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.resources.is_empty()
    }

    pub fn note(&mut self, invocation: &Call, done: Noted) {
        let event = app_event(
            Some(done.user),
            done.action,
            &invocation.plugin,
            done.details,
        );
        self.audit.push(acloud_base::audit::columns(&event));
    }

    fn find(&self, resource: &Resource) -> Option<&Touched> {
        self.resources
            .iter()
            .find(|one| one.kind == resource.kind && one.id == resource.id)
    }

    fn with(&self, touched: Touched) -> Result<Self> {
        let mut next = self.clone();
        next.resources
            .retain(|one| (&one.kind, &one.id) != (&touched.kind, &touched.id));
        next.resources.push(touched);
        if next.rows() > MAX_PENDING_ROWS {
            return Err(Error::Limit(
                "one transaction changes too many rights".into(),
            ));
        }
        Ok(next)
    }

    fn name(&mut self, people: Vec<i64>) {
        self.met.extend(people);
        self.met.sort_unstable();
        self.met.dedup();
    }

    fn rows(&self) -> usize {
        let shares = |one: &Touched| one.after["shares"].as_array().map_or(0, Vec::len);
        self.resources.iter().map(|one| 1 + shares(one)).sum()
    }

    fn without_trail(&self) -> Self {
        Self {
            audit: Vec::new(),
            ..self.clone()
        }
    }
}

impl Touched {
    fn note_guard(&mut self, write: &Write) {
        match write {
            Write::Guard { guard, .. } => self.guard = serde_json::to_value(guard).ok(),
            Write::Unregister { .. } => self.guard = None,
            _ => {}
        }
    }
}

async fn about_of(
    connection: &mut PgConnection,
    invocation: &Call,
    write: &Write,
) -> Result<Resource> {
    match write {
        Write::Revoke { share } => Ok(find_share(connection, invocation, *share).await?.0),
        Write::Register { kind, id }
        | Write::RegisterShared { kind, id, .. }
        | Write::Transfer { kind, id, .. }
        | Write::Unregister { kind, id }
        | Write::Share { kind, id, .. }
        | Write::Guard { kind, id, .. } => {
            check_reference(kind, id)?;
            Ok(owned(invocation, kind, id))
        }
    }
}

fn lost(error: sqlx::Error) -> Error {
    let state = error.as_database_error().and_then(|found| found.code());
    match state.as_deref() {
        Some("40001" | "40P01" | "23503" | "23505") => Error::Conflict(CHANGED.into()),
        _ => error.into(),
    }
}

impl Resources {
    pub async fn state_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        (kind, id): (&str, &str),
    ) -> Result<Value> {
        let state: Option<Value> =
            sqlx::query_scalar("SELECT acloud_plugin_host.resource_state($1, $2, $3, $4)")
                .bind(&invocation.plugin)
                .bind(&invocation.tenant)
                .bind(kind)
                .bind(id)
                .fetch_one(connection)
                .await?;
        Ok(state.unwrap_or_default())
    }

    pub async fn write_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        change: &Change,
    ) -> Result<()> {
        sqlx::query("SELECT acloud_plugin_host.write_rights($1, $2, $3)")
            .bind(&invocation.plugin)
            .bind(&invocation.tenant)
            .bind(Json(change))
            .execute(connection)
            .await
            .map_err(lost)?;
        Ok(())
    }

    pub async fn holding(
        &self,
        invocation: &Call,
        change: &Change,
    ) -> Result<Transaction<'static, Postgres>> {
        let mut tx = self.db.begin().await?;
        sqlx::query(PATIENCE).execute(&mut *tx).await?;
        if !change.is_empty() {
            self.write_on(&mut tx, invocation, &change.without_trail())
                .await?;
        }
        Ok(tx)
    }

    pub async fn pend(
        &self,
        invocation: &Call,
        change: &mut Change,
        write: Write,
    ) -> Result<Option<ResourceShare>> {
        let asker = self.asker(invocation).await?;
        if let Write::Guard { kind, id, guard } = &write {
            check_reference(kind, id)?;
            self.check_guard(invocation, kind, guard).await?;
        }
        let mut tx = self.holding(invocation, change).await?;
        let resource = about_of(&mut tx, invocation, &write).await?;
        let about = (resource.kind.as_str(), resource.id.as_str());
        let mut touched = match change.find(&resource) {
            Some(seen) => seen.clone(),
            None => {
                self.first_seen(&mut tx, invocation, asker, &resource)
                    .await?
            }
        };
        let named = write.named();
        touched.note_guard(&write);
        let (share, done) = self.run_on(&mut tx, invocation, asker, write).await?;
        touched.after = self.state_on(&mut tx, invocation, about).await?;
        tx.rollback().await?;
        let mut next = change.with(touched)?;
        next.directory |= asker.has_directory;
        next.name(named);
        next.note(invocation, done);
        *change = next;
        Ok(share)
    }

    async fn first_seen(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        asker: Asker,
        resource: &Resource,
    ) -> Result<Touched> {
        let about = (resource.kind.as_str(), resource.id.as_str());
        let before = self.state_on(connection, invocation, about).await?;
        let mine = if before.is_null() {
            Vec::new()
        } else {
            self.mine_on(connection, invocation, asker, resource)
                .await?
        };
        Ok(Touched {
            kind: resource.kind.clone(),
            id: resource.id.clone(),
            after: before.clone(),
            before,
            guard: None,
            mine,
        })
    }

    async fn run_on(
        &self,
        c: &mut PgConnection,
        by: &Call,
        asker: Asker,
        write: Write,
    ) -> Result<(Option<ResourceShare>, Noted)> {
        let user = asker.person;
        let done = match write {
            Write::Register { kind, id } => self.register_on(c, by, asker, (&kind, &id)).await?,
            Write::RegisterShared { kind, id, members } => {
                self.register_shared_on(c, by, asker, (&kind, &id), &members)
                    .await?
            }
            Write::Transfer { kind, id, owner } => {
                self.transfer_on(c, by, asker, (&kind, &id), owner).await?
            }
            Write::Unregister { kind, id } => {
                self.unregister_on(c, by, asker, (&kind, &id)).await?
            }
            Write::Share {
                kind,
                id,
                grantee,
                actions,
            } => {
                let to = (grantee, actions.as_slice());
                let (share, done) = self.share_on(c, by, asker, (&kind, &id), to).await?;
                return Ok((Some(share), done));
            }
            Write::Revoke { share } => self.revoke_share_on(c, by, user, share).await?,
            Write::Guard { kind, id, guard } => {
                self.guard_on(c, by, user, (&kind, &id), &guard).await?
            }
        };
        Ok((None, done))
    }

    async fn mine_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        asker: Asker,
        resource: &Resource,
    ) -> Result<Vec<String>> {
        let declared = self
            .declared(connection, invocation, &resource.kind)
            .await?;
        let standing = self
            .standing(connection, invocation, resource, asker.person)
            .await?;
        let held = standing.held(connection, asker.person).await?;
        let mut mine: Vec<String> = declared
            .actions()
            .iter()
            .filter(|action| held.may(action))
            .cloned()
            .collect();
        mine.extend(held.is_owner().then(|| OWNER.to_owned()));
        mine.extend(held.may_manage().then(|| MANAGER.to_owned()));
        Ok(mine)
    }

    pub async fn require_still(&self, invocation: &Call, change: &Change) -> Result<()> {
        let asker = self.asker(invocation).await?;
        if change.directory && !asker.has_directory {
            return Err(Error::Denied);
        }
        let mut connection = self.db.acquire().await?;
        for touched in change.resources.iter().filter(|one| !one.before.is_null()) {
            let resource = owned(invocation, &touched.kind, &touched.id);
            let now = self
                .mine_on(&mut connection, invocation, asker, &resource)
                .await?;
            if !touched.mine.iter().all(|right| now.contains(right)) {
                return Err(Error::Denied);
            }
        }
        Ok(())
    }

    pub async fn keep(&self, invocation: &Call, change: &Change) -> Result<String> {
        let token = sqlx::query_scalar(
            "INSERT INTO plugin_rights_pending (tenant, plugin_id, change)
             VALUES ($1, $2, $3) RETURNING token",
        )
        .bind(&invocation.tenant)
        .bind(&invocation.plugin)
        .bind(Json(change))
        .fetch_one(&self.db)
        .await?;
        Ok(token)
    }
}

pub async fn sweep_kept(connection: &mut PgConnection) -> acloud_base::Result<u64> {
    let swept =
        sqlx::query("DELETE FROM plugin_rights_pending WHERE expires_at <= clock_timestamp()")
            .execute(connection)
            .await?;
    Ok(swept.rows_affected())
}
