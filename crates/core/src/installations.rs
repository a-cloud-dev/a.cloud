use serde_json::Value;
use sqlx::PgPool;

use crate::Result;
use crate::secret::digest;

const KEPT_SECONDS: i64 = 3600;
const FINISHED_SECONDS: i64 = 86_400;
const IS_STOPPED: &str = "(app_installations.outcome IS NULL AND (
    app_installations.changed_at < extract(epoch FROM now()) - 3600
    OR (app_installations.server LIKE 'server-%' AND NOT EXISTS (
        SELECT 1 FROM cloud_servers s WHERE s.name = app_installations.server))))";

const FORGET_OLD: &str = "DELETE FROM app_installations
    WHERE outcome IS NOT NULL AND changed_at < extract(epoch FROM now()) - $1";
const END: &str = "UPDATE app_installations
    SET outcome = $4, changed_at = extract(epoch FROM now())::bigint
    WHERE app = $1 AND request = $2 AND server = $3 AND outcome IS NULL";
const DELIVERED: &str = "UPDATE app_installations SET is_told = true
    WHERE app = $1 AND request = $2 AND outcome IS NOT NULL";
const DELIVERED_TO: &str = "UPDATE app_installations SET is_told = true
    WHERE actor = $1 AND app = ANY($2)";

#[derive(Clone, Copy, Debug)]
pub struct Wanted<'a> {
    pub app: &'a str,
    pub name: &'a str,
    pub actor: i64,
    pub request: &'a str,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Running,
    Stopped,
    Over(Value),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Installation {
    pub app: String,
    pub name: String,
    pub state: State,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Begun {
    Here,
    Before(State),
    Another,
}

#[derive(sqlx::FromRow)]
struct Row {
    app: String,
    name: String,
    actor: i64,
    request: Vec<u8>,
    outcome: Option<Value>,
    is_stopped: bool,
}

impl Row {
    fn state(&self) -> State {
        match &self.outcome {
            Some(outcome) => State::Over(outcome.clone()),
            None if self.is_stopped => State::Stopped,
            None => State::Running,
        }
    }
}

#[derive(Clone)]
pub struct Installations {
    db: PgPool,
}

impl Installations {
    pub(crate) const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn begin(&self, wanted: Wanted<'_>, server: &str) -> Result<Begun> {
        sqlx::query(FORGET_OLD)
            .bind(KEPT_SECONDS)
            .execute(&self.db)
            .await?;
        let request = digest(wanted.request);
        let begun = sqlx::query(&format!(
            "INSERT INTO app_installations (app, name, actor, request, server, changed_at)
             VALUES ($1, $2, $3, $4, $5, extract(epoch FROM now())::bigint)
             ON CONFLICT (app) DO UPDATE SET name = excluded.name, actor = excluded.actor,
                 request = excluded.request, server = excluded.server, outcome = NULL,
                 is_told = false, changed_at = excluded.changed_at
             WHERE {IS_STOPPED} OR (app_installations.outcome IS NOT NULL
                 AND (app_installations.is_told
                     OR (app_installations.request, app_installations.actor)
                         <> (excluded.request, excluded.actor)))"
        ))
        .bind(wanted.app)
        .bind(wanted.name)
        .bind(wanted.actor)
        .bind(request.as_slice())
        .bind(server)
        .execute(&self.db)
        .await?;
        if begun.rows_affected() > 0 {
            return Ok(Begun::Here);
        }
        let found = self.row(wanted.app).await?;
        Ok(match found.filter(|row| row.request == request) {
            Some(row) => Begun::Before(row.state()),
            None => Begun::Another,
        })
    }

    pub async fn forget_finished(&self) -> Result<u64> {
        let forgotten = sqlx::query(FORGET_OLD).bind(FINISHED_SECONDS);
        Ok(forgotten.execute(&self.db).await?.rows_affected())
    }

    pub async fn end(&self, wanted: Wanted<'_>, server: &str, outcome: &Value) -> Result<()> {
        sqlx::query(END)
            .bind(wanted.app)
            .bind(digest(wanted.request).as_slice())
            .bind(server)
            .bind(outcome)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn state(&self, app: &str) -> Result<Option<State>> {
        Ok(self.row(app).await?.map(|row| row.state()))
    }

    pub async fn delivered(&self, app: &str, request: &str) -> Result<()> {
        sqlx::query(DELIVERED)
            .bind(app)
            .bind(digest(request).as_slice())
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn show_to(&self, actor: i64) -> Result<Vec<Installation>> {
        let rows: Vec<Row> = sqlx::query_as(&format!(
            "SELECT app, name, actor, request, outcome, {IS_STOPPED} AS is_stopped
             FROM app_installations WHERE NOT is_told ORDER BY name, app"
        ))
        .fetch_all(&self.db)
        .await?;
        let is_told = |row: &Row| row.actor == actor && row.state() != State::Running;
        let told: Vec<&str> = rows
            .iter()
            .filter(|row| is_told(row))
            .map(|row| row.app.as_str())
            .collect();
        if !told.is_empty() {
            sqlx::query(DELIVERED_TO)
                .bind(actor)
                .bind(&told)
                .execute(&self.db)
                .await?;
        }
        Ok(rows
            .iter()
            .filter(|row| row.actor == actor || row.state() == State::Running)
            .map(|row| Installation {
                app: row.app.clone(),
                name: row.name.clone(),
                state: row.state(),
            })
            .collect())
    }

    async fn row(&self, app: &str) -> Result<Option<Row>> {
        Ok(sqlx::query_as(&format!(
            "SELECT app, name, actor, request, outcome, {IS_STOPPED} AS is_stopped
             FROM app_installations WHERE app = $1"
        ))
        .bind(app)
        .fetch_optional(&self.db)
        .await?)
    }
}
