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
        | Write::ShareMany { kind, id, .. }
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
    ) -> Result<Shared> {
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
        let (shared, done) = self.run_on(&mut tx, invocation, asker, write).await?;
        touched.after = self.state_on(&mut tx, invocation, about).await?;
        tx.rollback().await?;
        let mut next = change.with(touched)?;
        next.directory |= asker.has_directory;
        next.name(named);
        for one in done {
            next.note(invocation, one);
        }
        *change = next;
        Ok(shared)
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
        let mut held = change.clone();
        held.told = Some(claim);
        let mut tx = self.holding(invocation, &held).await?;
        let about = (resource.kind.as_str(), resource.id.as_str());
        let mut touched = match held.find(&resource) {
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
        let mut next = held.with(touched)?;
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
