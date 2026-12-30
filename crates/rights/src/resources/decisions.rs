use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};
use acloud_people::{Administrator, By};
use serde_json::json;
use sqlx::PgConnection;

use super::Resource;
use super::held::keep_unanswered;
use super::kept::{DECIDED, Decision};
use super::left::is_here;
use super::ownership::move_owner;
use crate::AppRights;
use crate::audit::record_by;

const LOCK_ANSWERS: &str = "SELECT w.failed_at IS NULL AND coalesce(w.claimed_until
        > (extract(epoch FROM clock_timestamp()) * 1000000)::bigint, false)
    FROM plugin_work w JOIN plugin_resources r ON w.job_key = r.number::text
        AND (w.scope, w.tenant, w.plugin_id) = (r.tenant, r.tenant, r.plugin_id)
    WHERE r.number = $1 AND w.kind = 'event' AND w.payload ->> 'source' = 'platform'
      AND w.name IN ('thing.handed-over', 'thing.deleted')
    ORDER BY w.id FOR UPDATE OF w";
const NUMBER: &str = "SELECT number FROM plugin_resources
    WHERE (tenant, plugin_id, kind, resource_id) = ($1, $2, $3, $4)";
const LOCK: &str = "SELECT r.tenant, r.plugin_id, r.kind, r.resource_id, k.decided,
        EXISTS (SELECT 1 FROM plugins p WHERE p.id = r.plugin_id) AS is_installed,
        r.owner_id IS NOT NULL AND r.owner_id IS DISTINCT FROM k.to_person
            OR EXISTS (SELECT 1 FROM plugin_resource_shares s
                WHERE (s.tenant, s.plugin_id, s.kind, s.resource_id)
                      = (r.tenant, r.plugin_id, r.kind, r.resource_id)) AS is_passed_on
    FROM plugin_resources r JOIN plugin_resources_kept k USING (number)
    WHERE number = $1 FOR UPDATE OF r";
const EXISTS: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resources WHERE number = $1)";
const DECIDE: &str = "UPDATE plugin_resources_kept
    SET decided = $2, to_person = $3, decided_at = $4 WHERE number = $1";
const REOPEN: &str = "UPDATE plugin_resources_kept
    SET decided = NULL, to_person = NULL, decided_at = NULL, left_at = coalesce($2, left_at)
    WHERE number = $1";
const NOBODYS: &str = "UPDATE plugin_resources SET owner_id = NULL WHERE number = $1";
const NOT_LEFT: &str = "DELETE FROM plugin_resources_left WHERE number = $1";

fn refused(reason: &str) -> Error {
    Error::invalid("manager", reason)
}

#[derive(sqlx::FromRow)]
struct Locked {
    tenant: String,
    plugin_id: String,
    kind: String,
    resource_id: String,
    decided: Option<Decision>,
    is_installed: bool,
    is_passed_on: bool,
}

pub(super) struct Waiting {
    number: i64,
    tenant: String,
    resource: Resource,
}

pub async fn lock_answers(conn: &mut PgConnection, number: i64) -> Result<Vec<bool>> {
    Ok(sqlx::query_scalar(LOCK_ANSWERS)
        .bind(number)
        .fetch_all(conn)
        .await?)
}

pub(super) async fn lock_answers_about(
    conn: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
) -> Result<()> {
    let number: Option<i64> = sqlx::query_scalar(NUMBER)
        .bind(tenant)
        .bind(&resource.owner)
        .bind(&resource.kind)
        .bind(&resource.id)
        .fetch_optional(&mut *conn)
        .await?;
    if let Some(number) = number {
        lock_answers(conn, number).await?;
    }
    Ok(())
}

async fn lock(conn: &mut PgConnection, number: i64) -> Result<Option<Locked>> {
    let found: Option<Locked> = sqlx::query_as(LOCK)
        .bind(number)
        .fetch_optional(conn)
        .await?;
    match found {
        Some(found) if !found.is_installed => {
            Err(refused("its app is removed, install it again first"))
        }
        found => Ok(found),
    }
}

async fn missing(conn: &mut PgConnection, number: i64, reason: &str) -> Result<Error> {
    let exists: bool = sqlx::query_scalar(EXISTS)
        .bind(number)
        .fetch_one(conn)
        .await?;
    Ok(if exists {
        refused(reason)
    } else {
        Error::NotFound
    })
}

pub(super) async fn lock_kept(conn: &mut PgConnection, number: i64) -> Result<Option<Waiting>> {
    lock_answers(conn, number).await?;
    keep_unanswered(conn, number).await?;
    match lock(conn, number).await? {
        Some(found) if found.decided.is_some() => Err(refused(DECIDED)),
        found => Ok(found.map(|found| found.waiting(number))),
    }
}

pub(super) async fn set_decision(
    conn: &mut PgConnection,
    number: i64,
    (decision, to): (Decision, Option<i64>),
) -> Result<()> {
    sqlx::query(DECIDE)
        .bind(number)
        .bind(decision)
        .bind(to)
        .bind(unix_now())
        .execute(&mut *conn)
        .await?;
    sqlx::query(NOT_LEFT).bind(number).execute(conn).await?;
    Ok(())
}

pub(super) async fn reopen(
    conn: &mut PgConnection,
    number: i64,
    left_at: Option<i64>,
) -> Result<()> {
    sqlx::query(REOPEN)
        .bind(number)
        .bind(left_at)
        .execute(&mut *conn)
        .await?;
    sqlx::query(NOT_LEFT).bind(number).execute(conn).await?;
    Ok(())
}

impl Locked {
    fn waiting(self, number: i64) -> Waiting {
        Waiting {
            number,
            tenant: self.tenant,
            resource: Resource {
                owner: self.plugin_id,
                kind: self.kind,
                id: self.resource_id,
            },
        }
    }
}

impl Waiting {
    pub(super) async fn give(
        &self,
        conn: &mut PgConnection,
        by: Administrator<'_>,
        to: i64,
    ) -> Result<()> {
        let is_moved = is_here(conn, to).await.unwrap_or(false)
            && move_owner(conn, &self.tenant, &self.resource, to)
                .await
                .is_ok();
        if !is_moved {
            return Err(refused("name an active account"));
        }
        set_decision(conn, self.number, (Decision::Given, Some(to))).await?;
        self.note(conn, by, "iam.plugin_resource.manager", Some(to))
            .await
    }

    async fn note(
        &self,
        conn: &mut PgConnection,
        by: Administrator<'_>,
        action: &str,
        to: Option<i64>,
    ) -> Result<()> {
        let details = json!({"tenant": self.tenant, "kind": self.resource.kind,
            "id": self.resource.id, "user": to});
        record_by(conn, by, action, &self.resource.owner, details).await
    }
}

impl AppRights {
    pub async fn delete_left(&self, by: &By<'_>, number: i64) -> Result<()> {
        self.iam.manager(by).await?;
        let (mut tx, administrator) = by.begin_administering(&self.db).await?;
        let Some(waiting) = lock_kept(&mut tx, number).await? else {
            let reason = "only what an app left to administrators can be deleted here";
            return Err(missing(&mut tx, number, reason).await?);
        };
        set_decision(&mut tx, number, (Decision::Delete, None)).await?;
        waiting
            .note(&mut tx, administrator, "iam.plugin_resource.delete", None)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn take_back(&self, by: &By<'_>, number: i64) -> Result<()> {
        self.iam.manager(by).await?;
        let (mut tx, administrator) = by.begin_administering(&self.db).await?;
        let answers = lock_answers(&mut tx, number).await?;
        let Some(found) = lock(&mut tx, number).await? else {
            return Err(missing(&mut tx, number, "the app has already answered").await?);
        };
        if found.decided.is_none() {
            return Err(refused("nothing is decided yet"));
        }
        if answers.contains(&true) {
            return Err(refused("the app is answering right now"));
        }
        if found.is_passed_on {
            return Err(refused(
                "the new owner has already shared it or given it away",
            ));
        }
        sqlx::query(NOBODYS).bind(number).execute(&mut *tx).await?;
        reopen(&mut tx, number, None).await?;
        found
            .waiting(number)
            .note(
                &mut tx,
                administrator,
                "iam.plugin_resource.take_back",
                None,
            )
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
