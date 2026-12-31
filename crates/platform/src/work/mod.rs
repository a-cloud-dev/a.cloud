mod delivery;
mod fetches;
mod rest;
mod schedule;

pub use delivery::{Claim, Delivery, Work};
pub use fetches::Fetches;
pub use rest::WorkRest;

use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use sqlx::PgPool;
use sqlx::error::DatabaseError;
use sqlx::types::Json;

use acloud_base::clock::DatabaseClock;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

const PUT: &str = "SELECT acloud_plugin_host.put($1, $2, $3, $4)";
const DECLARED_JOB: &str = "SELECT EXISTS (
    SELECT 1 FROM plugin_component_live_members m,
        jsonb_array_elements(coalesce(m.manifest_json -> 'jobs', '[]')) AS job
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND job ->> 'name' = $5)";
const DECLARED_EVENT: &str = "SELECT EXISTS (
    SELECT 1 FROM plugin_component_live_members m,
        jsonb_array_elements(coalesce(m.manifest_json -> 'events', '[]')) AS event
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4
      AND event ->> 'name' = $5)";
const WAITING: &str = "SELECT count(*) FROM plugin_work WHERE plugin_id = $1 AND failed_at IS NULL";
const HAS_WAITING_KEY: &str = "SELECT EXISTS (SELECT 1 FROM plugin_work
    WHERE scope = $1 AND tenant = $2 AND plugin_id = $3 AND kind = 'job' AND name = $4
      AND job_key = $5 AND coalesce(agent_key, 0) = coalesce($6, 0)
      AND claimed_until IS NULL AND failed_at IS NULL)";

const MAX_WAITING: usize = 10_000;
const MAX_INPUT: usize = 64 * 1024;
const MAX_ID: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Effect {
    kind: &'static str,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_at: Option<i64>,
    payload: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewJob {
    pub name: String,
    pub input: String,
    pub run_at: Option<i64>,
    pub key: Option<String>,
}

impl Effect {
    pub fn size(&self) -> usize {
        self.name.len() + self.key.as_ref().map_or(0, String::len) + self.payload.to_string().len()
    }

    pub(crate) fn new(kind: &'static str, name: &str, key: Option<String>, payload: Value) -> Self {
        Self {
            kind,
            name: name.to_owned(),
            key,
            run_at: None,
            payload,
            agent: None,
        }
    }

    pub(crate) fn secret_state(&self, name: &str) -> Option<bool> {
        let is_named = self.key.as_deref() == Some(name);
        match self.kind {
            "secret-set" if is_named => Some(true),
            "secret-remove" if is_named => Some(false),
            _ => None,
        }
    }

    pub(crate) fn sets_secret_of(&self, person: Option<i64>) -> bool {
        self.kind == "secret-set" && self.payload["person"].as_i64() == person
    }

    pub(crate) fn kept_bytes(&self) -> u64 {
        if self.kind == "keep" {
            self.payload["size"].as_u64().unwrap_or_default()
        } else {
            0
        }
    }

    pub(crate) fn queues(&self, name: &str, key: &str) -> bool {
        self.kind == "job" && self.name == name && self.key.as_deref() == Some(key)
    }
}

fn not_kept(error: sqlx::Error) -> CapabilityError {
    let state = error.as_database_error().and_then(DatabaseError::code);
    match state.as_deref() {
        Some("23505") => {
            CapabilityError::Conflict("somebody else was faster, nothing was kept".into())
        }
        Some("54000") => CapabilityError::Limit("too many at once, nothing was kept".into()),
        _ => error.into(),
    }
}

fn invalid(message: &str) -> CapabilityError {
    CapabilityError::Invalid(message.to_owned())
}

pub(crate) fn check_name(name: &str) -> CapabilityResult<()> {
    let is_name = (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b));
    if is_name {
        Ok(())
    } else {
        Err(invalid("names are 1 to 64 of a-z 0-9 . _ -"))
    }
}

pub(crate) fn check_id(id: &str) -> CapabilityResult<()> {
    if (1..=MAX_ID).contains(&id.len()) {
        Ok(())
    } else {
        Err(invalid("ids and keys are 1 to 200 bytes"))
    }
}

fn published(name: &str, subject_kind: &str, subject_id: &str) -> CapabilityResult<Effect> {
    check_name(name)?;
    check_name(subject_kind)?;
    check_id(subject_id)?;
    Ok(Effect {
        kind: "published",
        name: name.to_owned(),
        key: None,
        run_at: None,
        payload: json!({"subject": {"kind": subject_kind, "id": subject_id}}),
        agent: None,
    })
}

pub fn withdrawn(subject_kind: &str, subject_id: &str) -> CapabilityResult<Effect> {
    check_name(subject_kind)?;
    check_id(subject_id)?;
    let subject = json!({"kind": subject_kind, "id": subject_id});
    let payload = json!({ "subject": subject });
    Ok(Effect::new("withdraw", "withdraw", None, payload))
}

pub fn cancelled(by: &Invocation, name: &str, key: &str) -> CapabilityResult<Effect> {
    check_name(name)?;
    check_id(key)?;
    Ok(Effect {
        kind: "cancel",
        name: name.to_owned(),
        key: Some(key.to_owned()),
        run_at: None,
        payload: Value::Null,
        agent: by.agent_key,
    })
}

pub(crate) fn require_queue_room(waiting: usize, adding: usize) -> CapabilityResult<()> {
    if waiting.saturating_add(adding) > MAX_WAITING {
        return Err(CapabilityError::Limit("too much work is waiting".into()));
    }
    Ok(())
}

#[derive(Clone)]
pub struct WorkQueue {
    db: PgPool,
    clock: DatabaseClock,
}

impl WorkQueue {
    pub fn new(db: PgPool) -> Self {
        let clock = DatabaseClock::new(db.clone());
        Self { db, clock }
    }

    pub async fn now(&self) -> CapabilityResult<i64> {
        Ok(self.clock.micros().await?)
    }

    pub async fn job(&self, by: &Invocation, job: NewJob) -> CapabilityResult<Effect> {
        check_name(&job.name)?;
        job.key.as_deref().map(check_id).transpose()?;
        if job.input.len() > MAX_INPUT {
            return Err(CapabilityError::Limit(
                "the input of a job is 64 KiB at most".into(),
            ));
        }
        if serde_json::from_str::<Value>(&job.input).is_err() {
            return Err(invalid("the input of a job is JSON"));
        }
        if !self.declares(DECLARED_JOB, by, &job.name).await? {
            return Err(invalid("the manifest does not declare this job"));
        }
        Ok(Effect {
            kind: "job",
            name: job.name,
            key: job.key,
            run_at: job.run_at,
            payload: json!({"input": job.input}),
            agent: by.agent_key,
        })
    }

    pub async fn event(
        &self,
        by: &Invocation,
        name: &str,
        subject: (&str, &str),
    ) -> CapabilityResult<Effect> {
        let mut effect = published(name, subject.0, subject.1)?;
        effect.agent = by.agent_key;
        if !self.declares(DECLARED_EVENT, by, name).await? {
            return Err(invalid("the manifest does not declare this event"));
        }
        Ok(effect)
    }

    async fn declares(
        &self,
        statement: &'static str,
        by: &Invocation,
        name: &str,
    ) -> CapabilityResult<bool> {
        Ok(sqlx::query_scalar(statement)
            .bind(&by.scope)
            .bind(by.generation)
            .bind(&by.plugin)
            .bind(&by.digest)
            .bind(name)
            .fetch_one(&self.db)
            .await?)
    }

    pub(crate) async fn waiting(&self, plugin: &str) -> CapabilityResult<usize> {
        let waiting: i64 = sqlx::query_scalar(WAITING)
            .bind(plugin)
            .fetch_one(&self.db)
            .await?;
        Ok(usize::try_from(waiting).unwrap_or(usize::MAX))
    }

    pub async fn is_waiting(
        &self,
        by: &Invocation,
        name: &str,
        key: &str,
    ) -> CapabilityResult<bool> {
        Ok(sqlx::query_scalar(HAS_WAITING_KEY)
            .bind(&by.scope)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(name)
            .bind(key)
            .bind(by.agent_key)
            .fetch_one(&self.db)
            .await?)
    }

    pub async fn apply(&self, by: &Invocation, effects: &[Effect]) -> CapabilityResult<()> {
        let (tenant, scope) = (&by.tenant, &by.scope);
        self.put(&by.plugin, tenant, scope, effects).await
    }

    pub(crate) async fn apply_on(
        &self,
        connection: &mut PgConnection,
        by: &Invocation,
        effects: &[Effect],
    ) -> CapabilityResult<()> {
        sqlx::query(PUT)
            .bind(&by.plugin)
            .bind(&by.tenant)
            .bind(&by.scope)
            .bind(Json(effects))
            .execute(connection)
            .await
            .map_err(not_kept)?;
        Ok(())
    }

    pub(crate) async fn put(
        &self,
        plugin: &str,
        tenant: &str,
        scope: &str,
        effects: &[Effect],
    ) -> CapabilityResult<()> {
        sqlx::query(PUT)
            .bind(plugin)
            .bind(tenant)
            .bind(scope)
            .bind(Json(effects))
            .execute(&self.db)
            .await
            .map_err(not_kept)?;
        Ok(())
    }
}
