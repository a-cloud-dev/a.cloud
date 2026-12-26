use acloud_base::Result;
use acloud_people::By;
use serde_json::{Value, json};
use sqlx::PgConnection;

use crate::grants::record;
use crate::refusals::{Refusal, decide};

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

const FORGET: &str = "DELETE FROM plugin_component_approvals WHERE scope = $1
    AND ((consumer, consumer_digest) = ($2, $3) OR (provider, provider_digest) = ($2, $3))";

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
    if wanted.run(tx, INSERT).await? == 0 {
        return Ok(if wanted.exists(tx).await? {
            Connected::Already
        } else {
            Connected::Undeclared
        });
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
    record(tx, administrator, action, wanted.consumer, details).await?;
    Ok(Connected::New)
}

pub async fn disconnect(
    tx: &mut PgConnection,
    unwanted: &Connection<'_>,
    by: &By<'_>,
) -> Result<bool> {
    let administrator = by.administering(tx).await?;
    decide(tx, unwanted.scope, &unwanted.refusal(), false, by).await?;
    if unwanted.run(tx, DELETE).await? == 0 {
        return Ok(false);
    }
    let details = unwanted.details(tx).await?;
    let action = "component.revoke_approval";
    record(tx, administrator, action, unwanted.consumer, details).await?;
    Ok(true)
}

pub async fn forget_connections(
    tx: &mut PgConnection,
    scope: &str,
    (app, digest): (&str, &str),
    by: &By<'_>,
) -> Result<()> {
    by.administering(tx).await?;
    sqlx::query(FORGET)
        .bind(scope)
        .bind(app)
        .bind(digest)
        .execute(tx)
        .await?;
    Ok(())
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
