use serde_json::Value;
use sqlx::types::Json;
use sqlx::{PgConnection, Postgres, Transaction};

use super::left::Left;
use super::sharing::find_share;
use super::{
    Asker, Change, ClaimedEvent, Gone, Noted, Resource, Resources, Shared, Touched, Write,
    check_reference, owned,
};
use crate::{Call, Error, Result};

const CHANGED: &str = "the rights changed meanwhile, try again";
const PATIENCE: &str = "SET LOCAL lock_timeout = '2s'";

const GROUPS_OF: &str =
    "SELECT group_id FROM group_members WHERE user_id = $1 AND group_id = ANY($2)";

async fn about_of(
    connection: &mut PgConnection,
    invocation: &Call,
    change: &Change,
    write: &Write,
) -> Result<Resource> {
    match write {
        Write::Revoke { share } => match change.holding_share(*share) {
            Some((kind, id)) => Ok(owned(invocation, kind, id)),
            None => Ok(find_share(connection, invocation, *share).await?.0),
        },
        Write::Register { kind, id }
        | Write::RegisterShared { kind, id, .. }
        | Write::Transfer { kind, id, .. }
        | Write::Unregister { kind, id }
        | Write::Share { kind, id, .. }
        | Write::ShareMany { kind, id, .. }
        | Write::Guard { kind, id, .. } => {
            check_reference(kind, id)?;
            Ok(owned(invocation, kind, id))
        }
    }
}

fn needed<'a>(resource: &'a Resource, write: &'a Write) -> Vec<(&'a str, &'a str)> {
    let mut needed = vec![(resource.kind.as_str(), resource.id.as_str())];
    if let Write::Guard { guard, .. } = write {
        let named = guard
            .rights()
            .map(|one| (one.kind.as_str(), one.id.as_str()));
        needed.extend(named);
    }
    needed
}

async fn groups_of(
    connection: &mut PgConnection,
    person: i64,
    touched: &Touched,
) -> Result<Vec<i64>> {
    let states = [&touched.before, &touched.after];
    let named: Vec<i64> = states
        .iter()
        .filter_map(|state| state["shares"].as_array())
        .flatten()
        .filter_map(|share| share["group_id"].as_i64())
        .collect();
    Ok(sqlx::query_scalar(GROUPS_OF)
        .bind(person)
        .bind(named)
        .fetch_all(connection)
        .await?)
}

async fn rules_now(connection: &mut PgConnection) -> Result<String> {
    Ok(sqlx::query_scalar("SELECT acloud_plugin_host.rules_now()")
        .fetch_one(connection)
        .await?)
}

fn lost(error: sqlx::Error) -> Error {
    let state = error.as_database_error().and_then(|found| found.code());
    match state.as_deref() {
        Some("40001" | "40P01" | "23503" | "23505") => Error::Conflict(CHANGED.into()),
        Some("42501") => Error::Denied,
        _ => error.into(),
    }
}

impl Change {
    fn said_by(&mut self, invocation: &Call, asker: Asker, rules: String, groups: Vec<i64>) {
        self.asker = Some(asker.person);
        self.scope.clone_from(&invocation.scope);
        self.rules = Some(rules);
        self.directory |= asker.has_directory;
        self.groups.extend(groups);
        self.groups.sort_unstable();
        self.groups.dedup();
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
            self.write_on(&mut tx, invocation, change).await?;
        }
        Ok(tx)
    }

    pub async fn pend(
        &self,
        invocation: &Call,
        change: &mut Change,
        write: Write,
    ) -> Result<Shared> {
        let asker = self.asker(invocation).await?;
        if let Write::Guard { kind, id, guard } = &write {
            check_reference(kind, id)?;
            self.check_guard(invocation, kind, guard).await?;
        }
        change.take(&write)?;
        let resource = self.concerned(invocation, change, &write).await?;
        let needed = needed(&resource, &write);
        let mut tx = self.holding(invocation, &change.only(&needed)).await?;
        let rules = match &change.rules {
            Some(rules) => rules.clone(),
            None => rules_now(&mut tx).await?,
        };
        let mut touched = match change.find(&resource) {
            Some(seen) => seen.clone(),
            None => self.first_seen(&mut tx, invocation, &resource).await?,
        };
        let about = (resource.kind.clone(), resource.id.clone());
        let named = write.named();
        let (shared, done) = self.run_on(&mut tx, invocation, asker, write).await?;
        let about = (about.0.as_str(), about.1.as_str());
        touched.after = self.state_on(&mut tx, invocation, about).await?;
        let groups = groups_of(&mut tx, asker.person, &touched).await?;
        tx.rollback().await?;
        let mut next = change.with(touched)?;
        next.said_by(invocation, asker, rules, groups);
        next.name(named);
        for one in done {
            next.note(invocation, one);
        }
        *change = next;
        Ok(shared)
    }

    async fn concerned(
        &self,
        invocation: &Call,
        change: &Change,
        write: &Write,
    ) -> Result<Resource> {
        let mut lookup = self.db.acquire().await?;
        about_of(&mut lookup, invocation, change, write).await
    }

    async fn first_seen(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        resource: &Resource,
    ) -> Result<Touched> {
        let about = (resource.kind.as_str(), resource.id.as_str());
        let before = self.state_on(connection, invocation, about).await?;
        Ok(Touched {
            kind: resource.kind.clone(),
            id: resource.id.clone(),
            after: before.clone(),
            before,
            left: None,
        })
    }

    async fn run_on(
        &self,
        c: &mut PgConnection,
        by: &Call,
        asker: Asker,
        write: Write,
    ) -> Result<(Shared, Vec<Noted>)> {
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
                return Ok((Shared::One(share), vec![done]));
            }
            Write::ShareMany { kind, id, members } => {
                let (shares, done) = self
                    .share_many_on(c, by, asker, (&kind, &id), &members)
                    .await?;
                return Ok((Shared::Many(shares), done));
            }
            Write::Revoke { share } => self.revoke_share_on(c, by, user, share).await?,
            Write::Guard { kind, id, guard } => {
                self.guard_on(c, by, user, (&kind, &id), &guard).await?
            }
        };
        Ok((Shared::Nothing, vec![done]))
    }

    pub async fn pend_left(
        &self,
        left: Left<'_>,
        claim: ClaimedEvent,
        change: &mut Change,
        (resource, what): (Resource, Gone),
    ) -> Result<()> {
        let invocation = left.by;
        let about = (resource.kind.as_str(), resource.id.as_str());
        let mut held = change.only(&[about]);
        held.told = Some(claim.clone());
        let mut tx = self.holding(invocation, &held).await?;
        let rules = match &change.rules {
            Some(rules) => rules.clone(),
            None => rules_now(&mut tx).await?,
        };
        let mut touched = match change.find(&resource) {
            Some(seen) => seen.clone(),
            None => {
                let before = self.state_on(&mut tx, invocation, about).await?;
                Touched {
                    kind: resource.kind.clone(),
                    id: resource.id.clone(),
                    after: before.clone(),
                    before,
                    ..Touched::default()
                }
            }
        };
        let done = match what {
            Gone::HandOver { to } => left.hand_over(&mut tx, &resource, to).await?,
            Gone::LetGo => left.let_go(&mut tx, &resource).await?,
        };
        touched.left = Some(left.person);
        touched.after = self.state_on(&mut tx, invocation, about).await?;
        tx.rollback().await?;
        let mut next = change.with(touched)?;
        next.told = Some(claim);
        next.rules = Some(rules);
        next.note(invocation, done);
        *change = next;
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
