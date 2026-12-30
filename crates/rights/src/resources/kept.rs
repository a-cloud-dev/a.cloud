use acloud_base::hidden::without_hidden;
use acloud_base::secret::unix_now;
use serde_json::json;
use sqlx::PgConnection;

use super::decisions::lock_answers_about;
use super::declared::declared_on;
use super::left::Left;
use super::ownership::{delete, insert_resource};
use super::{Resource, check_reference};
use crate::audit::record;
use crate::{Call, Error, Principal, Result};

const LONGEST_NAME: usize = 120;
pub const LEFT_PER_APP: i64 = 1000;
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
const STATE: &str = "SELECT decided FROM plugin_resources_kept WHERE number = $1";
const COUNT: &str = "SELECT count(*) FROM plugin_resources_kept k
    JOIN plugin_resources r USING (number) WHERE (r.tenant, r.plugin_id) = ($1, $2)";
const IS_CHOSEN_FOR: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resources_left l
        JOIN people_gone g USING (person)
        JOIN users u ON u.id = g.to_user AND NOT u.is_disabled
        WHERE l.number = $1)
    AND NOT EXISTS (SELECT 1 FROM plugin_resources_kept WHERE number = $1)";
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
    pub may_be_done: bool,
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

async fn is_first(
    conn: &mut PgConnection,
    by: &Call,
    (number, resource): (i64, &Resource),
) -> Result<bool> {
    let state: Option<Option<Decision>> = sqlx::query_scalar(STATE)
        .bind(number)
        .fetch_optional(&mut *conn)
        .await?;
    match state {
        Some(Some(Decision::Delete)) => Err(Error::Conflict(DECIDED.into())),
        Some(decided) => Ok(decided.is_some()),
        None => {
            let count: i64 = sqlx::query_scalar(COUNT)
                .bind(&by.tenant)
                .bind(&resource.owner)
                .fetch_one(conn)
                .await?;
            if count >= LEFT_PER_APP {
                return Err(Error::Limit(format!(
                    "administrators have to decide about {LEFT_PER_APP} things of this app first"
                )));
            }
            Ok(true)
        }
    }
}

async fn keep(
    conn: &mut PgConnection,
    by: &Call,
    (number, resource): (i64, &Resource),
    leaves: &Leaves,
) -> Result<()> {
    let size = leaves.size.map(i64::try_from).transpose();
    let size = size.map_err(|_| Error::Invalid("this size is too large".into()))?;
    let is_first = is_first(conn, by, (number, resource)).await?;
    sqlx::query(NOBODYS)
        .bind(number)
        .execute(&mut *conn)
        .await?;
    sqlx::query(KEEP)
        .bind(number)
        .bind(plain(&leaves.name))
        .bind(size)
        .bind(unix_now())
        .execute(&mut *conn)
        .await?;
    if !is_first {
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
        lock_answers_about(conn, &self.by.tenant, resource).await?;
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
    lock_answers_about(conn, &by.tenant, resource).await?;
    let number = match find(conn, by, resource).await? {
        Some((_, true)) => return Err(Error::Conflict("others still have it".into())),
        Some((number, false)) => {
            let is_chosen_for: bool = sqlx::query_scalar(IS_CHOSEN_FOR)
                .bind(number)
                .fetch_one(&mut *conn)
                .await?;
            if is_chosen_for {
                return Err(Error::Conflict("somebody was chosen to get it".into()));
            }
            number
        }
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
    if decision == Decision::Given && found.owner_id.is_none() {
        return Ok(Ended::Nothing);
    }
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
