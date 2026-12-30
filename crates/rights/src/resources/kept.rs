use acloud_base::hidden::without_hidden;
use acloud_base::secret::unix_now;
use serde_json::json;
use sqlx::PgConnection;

use super::declared::declared_on;
use super::left::{Left, is_here};
use super::ownership::{delete, insert_resource, move_owner};
use super::{Resource, check_reference};
use crate::audit::{record, record_by};
use crate::{AppRights, Call, Error, Principal, Result};
use acloud_people::{Administrator, By};

const LONGEST_NAME: usize = 120;
pub(super) const DECIDED: &str = "an administrator has already decided";

const HEARS: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_subscriptions
    WHERE (scope, consumer, consumer_digest, source, name)
          = ($1, $2, $3, 'platform', 'person.removed'))";
const FIND: &str = "SELECT r.number, NOT (r.owner_id IS NULL
        AND NOT EXISTS (SELECT 1 FROM plugin_resource_shares s
            WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
                  = (r.tenant, r.plugin_id, r.kind, r.resource_id))) AS is_had
    FROM plugin_resources r
    WHERE (r.tenant, r.plugin_id, r.kind, r.resource_id) = ($1, $2, $3, $4)
    FOR UPDATE OF r";
const NOBODYS: &str = "UPDATE plugin_resources SET shared = false WHERE number = $1 AND shared";
const KEEP: &str = "INSERT INTO plugin_resources_kept AS k (number, name, size, left_at)
    VALUES ($1, $2, $3, $4)
    ON CONFLICT (number) DO UPDATE SET name = excluded.name, size = excluded.size,
        left_at = CASE WHEN k.decided IS NULL THEN k.left_at ELSE excluded.left_at END,
        decided = NULL, to_person = NULL, decided_at = NULL
    WHERE (k.name, k.size, k.decided) IS DISTINCT FROM (excluded.name, excluded.size, NULL)";
const IS_TO_BE_DELETED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resources_kept
    WHERE number = $1 AND decided = 'delete')";
const LOCK: &str = "SELECT r.tenant, r.plugin_id, r.kind, r.resource_id, k.decided IS NOT NULL
    FROM plugin_resources r JOIN plugin_resources_kept k USING (number)
    WHERE number = $1 FOR UPDATE OF r";
const EXISTS: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resources WHERE number = $1)";
const DECIDE: &str = "UPDATE plugin_resources_kept
    SET decided = $2, to_person = $3, decided_at = $4 WHERE number = $1";
const NOT_LEFT: &str = "DELETE FROM plugin_resources_left WHERE number = $1";
const OWNER: &str = "SELECT owner_id FROM plugin_resources
    WHERE (tenant, plugin_id, kind, resource_id) = ($1, $2, $3, $4)";
const LOCK_DECISION: &str = "SELECT r.number, k.name, r.owner_id, k.to_person
    FROM plugin_resources r JOIN plugin_resources_kept k USING (number)
    WHERE (r.tenant, r.plugin_id, r.kind, r.resource_id) = ($1, $2, $3, $4) AND k.decided = $5
    FOR UPDATE OF r";
const END: &str = "DELETE FROM plugin_resources_kept WHERE number = $1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Decision {
    Given,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub name: Option<String>,
    pub size: Option<i64>,
    pub left_at: i64,
    pub decided: Option<Decision>,
    pub decided_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaves {
    pub name: String,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Given { to: i64, name: Option<String> },
    Deleted,
    Nothing,
}

#[derive(sqlx::FromRow)]
struct Answered {
    number: i64,
    name: Option<String>,
    owner_id: Option<i64>,
    to_person: Option<i64>,
}

fn plain(name: &str) -> Option<String> {
    let spaced = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let shown = without_hidden(&spaced);
    let line = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = line.chars().take(LONGEST_NAME).collect();
    Some(without_hidden(short.trim_end())).filter(|name| !name.is_empty())
}

async fn keep(
    conn: &mut PgConnection,
    by: &Call,
    (number, resource): (i64, &Resource),
    leaves: &Leaves,
) -> Result<()> {
    let size = leaves.size.map(i64::try_from).transpose();
    let size = size.map_err(|_| Error::Invalid("this size is too large".into()))?;
    let is_to_be_deleted: bool = sqlx::query_scalar(IS_TO_BE_DELETED)
        .bind(number)
        .fetch_one(&mut *conn)
        .await?;
    if is_to_be_deleted {
        return Err(Error::Conflict(DECIDED.into()));
    }
    sqlx::query(NOBODYS)
        .bind(number)
        .execute(&mut *conn)
        .await?;
    let kept = sqlx::query(KEEP)
        .bind(number)
        .bind(plain(&leaves.name))
        .bind(size)
        .bind(unix_now())
        .execute(&mut *conn)
        .await?;
    if kept.rows_affected() == 0 {
        return Ok(());
    }
    note(conn, &by.tenant, resource, "component.leave").await
}

async fn note(
    conn: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    action: &str,
) -> Result<()> {
    let details = json!({"tenant": tenant, "kind": resource.kind, "id": resource.id});
    Ok(record(conn, None, action, &resource.owner, details).await?)
}

async fn find(
    conn: &mut PgConnection,
    by: &Call,
    resource: &Resource,
) -> Result<Option<(i64, bool)>> {
    Ok(sqlx::query_as(FIND)
        .bind(&by.tenant)
        .bind(&resource.owner)
        .bind(&resource.kind)
        .bind(&resource.id)
        .fetch_optional(conn)
        .await?)
}

impl Left<'_> {
    pub async fn leave(
        self,
        conn: &mut PgConnection,
        resource: &Resource,
        leaves: &Leaves,
    ) -> Result<()> {
        let number = self.nobodys(conn, resource).await?;
        keep(conn, self.by, (number, resource), leaves).await
    }
}

pub async fn leave_later(
    conn: &mut PgConnection,
    by: &Call,
    resource: &Resource,
    leaves: &Leaves,
) -> Result<()> {
    check_reference(&resource.kind, &resource.id)?;
    let hears: bool = sqlx::query_scalar(HEARS)
        .bind(&by.scope)
        .bind(&by.plugin)
        .bind(&by.digest)
        .fetch_one(&mut *conn)
        .await?;
    if by.principal != Principal::Service(by.plugin.clone()) || !hears {
        return Err(Error::Denied);
    }
    declared_on(conn, by, &resource.kind).await?;
    let number = match find(conn, by, resource).await? {
        Some((_, true)) => return Err(Error::Conflict("others still have it".into())),
        Some((number, false)) => number,
        None => {
            insert_resource(conn, &by.tenant, resource, None).await?;
            let added = find(conn, by, resource).await?;
            added.ok_or(Error::Unavailable)?.0
        }
    };
    keep(conn, by, (number, resource), leaves).await
}

pub async fn new_owner(
    conn: &mut PgConnection,
    by: &Call,
    resource: &Resource,
) -> Result<Option<i64>> {
    let found: Option<Option<i64>> = sqlx::query_scalar(OWNER)
        .bind(&by.tenant)
        .bind(&resource.owner)
        .bind(&resource.kind)
        .bind(&resource.id)
        .fetch_optional(conn)
        .await?;
    Ok(found.flatten())
}

pub async fn end(
    conn: &mut PgConnection,
    by: &Call,
    resource: &Resource,
    decision: Decision,
) -> Result<Ended> {
    let found: Option<Answered> = sqlx::query_as(LOCK_DECISION)
        .bind(&by.tenant)
        .bind(&resource.owner)
        .bind(&resource.kind)
        .bind(&resource.id)
        .bind(decision)
        .fetch_optional(&mut *conn)
        .await?;
    let Some(found) = found else {
        return Ok(Ended::Nothing);
    };
    if decision == Decision::Delete {
        delete(conn, &by.tenant, resource).await?;
        note(conn, &by.tenant, resource, "component.unregister").await?;
        return Ok(Ended::Deleted);
    }
    sqlx::query(END)
        .bind(found.number)
        .execute(&mut *conn)
        .await?;
    note(conn, &by.tenant, resource, "component.settle").await?;
    Ok(
        match found.owner_id.filter(|_| found.owner_id == found.to_person) {
            Some(to) => Ended::Given {
                to,
                name: found.name,
            },
            None => Ended::Nothing,
        },
    )
}

fn refused(reason: &str) -> acloud_base::Error {
    acloud_base::Error::invalid("manager", reason)
}

pub(super) struct Waiting {
    number: i64,
    tenant: String,
    resource: Resource,
}

pub(super) async fn lock_kept(
    conn: &mut PgConnection,
    number: i64,
) -> acloud_base::Result<Option<Waiting>> {
    let found: Option<(String, String, String, String, bool)> = sqlx::query_as(LOCK)
        .bind(number)
        .fetch_optional(conn)
        .await?;
    match found {
        Some((_, _, _, _, true)) => Err(refused(DECIDED)),
        Some((tenant, owner, kind, id, false)) => Ok(Some(Waiting {
            number,
            tenant,
            resource: Resource { owner, kind, id },
        })),
        None => Ok(None),
    }
}

impl Waiting {
    pub(super) async fn give(
        &self,
        conn: &mut PgConnection,
        by: Administrator<'_>,
        to: i64,
    ) -> acloud_base::Result<()> {
        let is_moved = is_here(conn, to).await.unwrap_or(false)
            && move_owner(conn, &self.tenant, &self.resource, to)
                .await
                .is_ok();
        if !is_moved {
            return Err(refused("name an active account"));
        }
        let decided = (Decision::Given, Some(to));
        self.note_decision(conn, by, decided, "iam.plugin_resource.manager")
            .await
    }

    async fn note_decision(
        &self,
        conn: &mut PgConnection,
        by: Administrator<'_>,
        (decision, to): (Decision, Option<i64>),
        action: &str,
    ) -> acloud_base::Result<()> {
        sqlx::query(DECIDE)
            .bind(self.number)
            .bind(decision)
            .bind(to)
            .bind(unix_now())
            .execute(&mut *conn)
            .await?;
        sqlx::query(NOT_LEFT)
            .bind(self.number)
            .execute(&mut *conn)
            .await?;
        let details = json!({"tenant": self.tenant, "kind": self.resource.kind,
            "id": self.resource.id, "user": to});
        record_by(conn, by, action, &self.resource.owner, details).await
    }
}

impl AppRights {
    pub async fn delete_left(&self, by: &By<'_>, number: i64) -> acloud_base::Result<()> {
        self.iam.manager(by).await?;
        let (mut tx, administrator) = by.begin_administering(&self.db).await?;
        let Some(waiting) = lock_kept(&mut tx, number).await? else {
            let exists: bool = sqlx::query_scalar(EXISTS)
                .bind(number)
                .fetch_one(&mut *tx)
                .await?;
            return Err(if exists {
                refused("only what an app left to administrators can be deleted here")
            } else {
                acloud_base::Error::NotFound
            });
        };
        let decided = (Decision::Delete, None);
        waiting
            .note_decision(
                &mut tx,
                administrator,
                decided,
                "iam.plugin_resource.delete",
            )
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn a_name_that_ends_in_hidden_signs_or_is_cut_stays_one_clean_line() {
        assert_eq!(plain("a \u{200b} b").as_deref(), Some("a b"));
        assert_eq!(plain(&"é ".repeat(200)).unwrap().chars().count(), 119);
        assert_eq!(plain(" \u{202e}\u{7}\n"), None);
    }
}
