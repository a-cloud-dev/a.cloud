use acloud_base::Result;
use acloud_people::By;
use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::audit::record_by;
use crate::grants::lock_scope;
use crate::refusals::{Refusal, remember};

const EXISTS: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_approvals
    WHERE (scope, consumer, consumer_digest, interface_id, provider, provider_digest)
        = ($1, $2, $3, $4, $5, $6))";

const INSERT: &str = include_str!("../sql/connect.sql");

const DELETE: &str = "DELETE FROM plugin_component_approvals
    WHERE (scope, consumer, consumer_digest, interface_id, provider, provider_digest)
        = ($1, $2, $3, $4, $5, $6)";

const REPLACED: &str = "DELETE FROM plugin_component_approvals
    WHERE (scope, consumer, consumer_digest, interface_id) = ($1, $2, $3, $4) AND provider <> $5
    RETURNING provider";

const PROVIDED: &str = "SELECT provided
    FROM plugin_component_artifacts a
    CROSS JOIN LATERAL jsonb_array_elements(a.manifest_json -> 'provides') AS provided
    WHERE (a.plugin_id, a.digest) = ($1, $2)
      AND provided ->> 'interface' = split_part($3, '@', 1)";

const CLEAR: &str = "DELETE FROM plugin_component_approvals WHERE scope = $1
    AND ((consumer, consumer_digest) = ($2, $3) OR (provider, provider_digest) = ($2, $3))
    RETURNING interface_id";

#[derive(Clone, Copy, Debug)]
pub struct Connection<'a> {
    pub scope: &'a str,
    pub consumer: &'a str,
    pub consumer_digest: &'a str,
    pub interface: &'a str,
    pub provider: &'a str,
    pub provider_digest: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connected {
    New,
    Already,
    Undeclared,
}

impl Connection<'_> {
    pub fn refusal(&self) -> Refusal {
        Refusal::connection(self.consumer, self.interface, self.provider)
    }

    async fn run(&self, c: &mut PgConnection, statement: &'static str) -> Result<u64> {
        let done = sqlx::query(statement)
            .bind(self.scope)
            .bind(self.consumer)
            .bind(self.consumer_digest)
            .bind(self.interface)
            .bind(self.provider)
            .bind(self.provider_digest)
            .execute(c)
            .await?;
        Ok(done.rows_affected())
    }

    async fn lock(&self, c: &mut PgConnection) -> Result<()> {
        lock_scope(c, self.scope).await?;
        sqlx::query("SELECT id FROM plugins WHERE id IN ($1, $2) ORDER BY id FOR SHARE")
            .bind(self.consumer)
            .bind(self.provider)
            .execute(c)
            .await?;
        Ok(())
    }

    async fn exists(&self, c: &mut PgConnection) -> Result<bool> {
        Ok(sqlx::query_scalar(EXISTS)
            .bind(self.scope)
            .bind(self.consumer)
            .bind(self.consumer_digest)
            .bind(self.interface)
            .bind(self.provider)
            .bind(self.provider_digest)
            .fetch_one(c)
            .await?)
    }

    async fn details(&self, c: &mut PgConnection) -> Result<Value> {
        let provided: Option<Value> = sqlx::query_scalar(PROVIDED)
            .bind(self.provider)
            .bind(self.provider_digest)
            .bind(self.interface)
            .fetch_optional(c)
            .await?;
        let mut details = json!({
            "scope": self.scope,
            "interface": self.interface,
            "consumer_digest": self.consumer_digest,
            "provider": self.provider,
            "provider_digest": self.provider_digest,
        });
        if let Some(provided) = provided {
            details["reads"] = named(&provided["reads"]);
            details["changes"] = named(&provided["changes"]);
            details["personal"] = json!((provided["personal"] == true).to_string());
        }
        Ok(details)
    }
}

pub async fn connect(
    tx: &mut PgConnection,
    wanted: &Connection<'_>,
    by: &By<'_>,
) -> Result<Connected> {
    let administrator = by.administering(tx).await?;
    wanted.lock(tx).await?;
    let is_new = wanted.run(tx, INSERT).await? != 0;
    if !is_new && !wanted.exists(tx).await? {
        return Ok(Connected::Undeclared);
    }
    let is_no_longer_refused = remember(tx, wanted.scope, &wanted.refusal(), true).await?;
    let outcome = if is_new {
        Connected::New
    } else {
        Connected::Already
    };
    if !is_new && !is_no_longer_refused {
        return Ok(outcome);
    }
    let replaced: Vec<String> = sqlx::query_scalar(REPLACED)
        .bind(wanted.scope)
        .bind(wanted.consumer)
        .bind(wanted.consumer_digest)
        .bind(wanted.interface)
        .bind(wanted.provider)
        .fetch_all(&mut *tx)
        .await?;
    let mut details = wanted.details(tx).await?;
    if !replaced.is_empty() {
        details["replaces"] = json!(replaced.join(", "));
    }
    let action = "component.approve";
    record_by(tx, administrator, action, wanted.consumer, details).await?;
    Ok(outcome)
}

pub async fn disconnect(
    tx: &mut PgConnection,
    unwanted: &Connection<'_>,
    by: &By<'_>,
) -> Result<bool> {
    let administrator = by.administering(tx).await?;
    unwanted.lock(tx).await?;
    let is_newly_refused = remember(tx, unwanted.scope, &unwanted.refusal(), false).await?;
    let is_removed = unwanted.run(tx, DELETE).await? != 0;
    if !is_removed && !is_newly_refused {
        return Ok(false);
    }
    let details = unwanted.details(tx).await?;
    let action = "component.revoke_approval";
    record_by(tx, administrator, action, unwanted.consumer, details).await?;
    Ok(is_removed)
}

pub async fn clear_connections(
    tx: &mut PgConnection,
    scope: &str,
    (app, digest): (&str, &str),
    by: &By<'_>,
) -> Result<()> {
    let administrator = by.administering(tx).await?;
    lock_scope(tx, scope).await?;
    let removed: Vec<String> = sqlx::query_scalar(CLEAR)
        .bind(scope)
        .bind(app)
        .bind(digest)
        .fetch_all(&mut *tx)
        .await?;
    if removed.is_empty() {
        return Ok(());
    }
    let details = json!({"scope": scope, "interfaces": removed.join(", ")});
    record_by(
        tx,
        administrator,
        "component.replace_approvals",
        app,
        details,
    )
    .await
}

fn named(functions: &Value) -> Value {
    let names: Vec<&str> = functions
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    json!(names.join(", "))
}
