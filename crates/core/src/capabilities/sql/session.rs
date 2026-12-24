use std::sync::Arc;

use serde_json::Value;
use sqlx::pool::PoolConnection;
use sqlx::postgres::PgArguments;
use sqlx::{Executor, Postgres};
use tokio::sync::OwnedSemaphorePermit;

use super::bounded::Bounded;
use super::errors;
use super::gate;
use super::run::{Failure, fetch};
use super::values::{Rows, SqlValue, arguments};
use super::{SqlHost, SqlLimits};
use crate::capabilities::{CapabilityError, CapabilityResult, Invocation};

const MARK: &str = "SAVEPOINT acloud_mark";
const KEEP_MARK: &str = "RELEASE SAVEPOINT acloud_mark";
const UNDO_TO_MARK: &str = "ROLLBACK TO SAVEPOINT acloud_mark";
const EMIT: &str = "SELECT acloud_plugin_host.emit($1, $2)";

pub(super) struct Held {
    pub(super) connection: PoolConnection<Postgres>,
    pub(super) is_settled: bool,
    pub(super) bounded: Arc<Bounded>,
    pub(super) trips_before: usize,
    pub(super) _permits: [OwnedSemaphorePermit; 2],
}

impl Drop for Held {
    fn drop(&mut self) {
        if !self.is_settled {
            self.connection.close_on_drop();
        }
    }
}

impl Held {
    fn was_cut_off(&self, error: &sqlx::Error) -> bool {
        !matches!(error, sqlx::Error::Database(_)) && self.bounded.trips() > self.trips_before
    }

    async fn command(&mut self, command: &'static str) -> Result<(), sqlx::Error> {
        self.connection.execute(command).await.map(drop)
    }

    async fn finish(mut self, command: &'static str) -> CapabilityResult<()> {
        let outcome = self.command(command).await;
        self.is_settled = outcome.is_ok() || errors_leave_it_usable(&outcome);
        outcome.map_err(errors::map)
    }
}

fn too_large() -> CapabilityError {
    CapabilityError::Limit("the result has too many bytes".into())
}

fn errors_leave_it_usable(outcome: &Result<(), sqlx::Error>) -> bool {
    matches!(outcome, Err(sqlx::Error::Database(_)))
}

struct Open {
    held: Held,
    has_failed: bool,
}

enum Transaction {
    None,
    Open(Box<Open>),
    Lost,
}

pub struct SqlSession {
    host: SqlHost,
    plugin: String,
    tenant: String,
    transaction: Transaction,
    read_only: bool,
}

impl SqlHost {
    pub fn session(&self, invocation: &Invocation) -> SqlSession {
        SqlSession {
            host: self.clone(),
            plugin: invocation.plugin.clone(),
            tenant: invocation.tenant.clone(),
            transaction: Transaction::None,
            read_only: false,
        }
    }
}

fn no_transaction() -> CapabilityError {
    CapabilityError::Invalid("no transaction is open".into())
}

fn failed_transaction() -> CapabilityError {
    CapabilityError::Conflict("the transaction failed, roll it back".into())
}

impl SqlSession {
    #[must_use]
    pub fn reading_only(self, read_only: bool) -> Self {
        Self { read_only, ..self }
    }

    fn opening(&self) -> &'static str {
        if self.read_only {
            "BEGIN READ ONLY"
        } else {
            "BEGIN"
        }
    }

    pub fn holds_transaction(&self) -> bool {
        !matches!(self.transaction, Transaction::None)
    }

    pub async fn begin(&mut self) -> CapabilityResult<()> {
        if self.holds_transaction() {
            return Err(CapabilityError::Invalid(
                "a transaction is already open".into(),
            ));
        }
        let mut held = self.host.acquire(&self.plugin, &self.tenant).await?;
        held.command(self.opening()).await.map_err(errors::map)?;
        self.transaction = Transaction::Open(Box::new(Open {
            held,
            has_failed: false,
        }));
        Ok(())
    }

    fn take(&mut self) -> CapabilityResult<Box<Open>> {
        match std::mem::replace(&mut self.transaction, Transaction::Lost) {
            Transaction::Open(open) => Ok(open),
            Transaction::Lost => Err(failed_transaction()),
            Transaction::None => {
                self.transaction = Transaction::None;
                Err(no_transaction())
            }
        }
    }

    async fn end(&mut self, open: Box<Open>, command: &'static str) -> CapabilityResult<()> {
        let outcome = open.held.finish(command).await;
        self.transaction = Transaction::None;
        outcome
    }

    pub async fn commit(&mut self) -> CapabilityResult<()> {
        let open = self.take()?;
        if open.has_failed {
            self.end(open, "ROLLBACK").await?;
            return Err(CapabilityError::Conflict(
                "a statement failed, the transaction was rolled back".into(),
            ));
        }
        self.end(open, "COMMIT").await
    }

    pub(crate) async fn savepoint(&mut self) -> CapabilityResult<()> {
        let mut open = self.take()?;
        if open.has_failed {
            self.transaction = Transaction::Open(open);
            return Err(failed_transaction());
        }
        open.held.command(MARK).await.map_err(errors::map)?;
        self.transaction = Transaction::Open(open);
        Ok(())
    }

    pub(crate) async fn release_savepoint(&mut self) -> CapabilityResult<()> {
        let mut open = self.take()?;
        if open.has_failed {
            self.transaction = Transaction::Open(open);
            self.rollback_to_savepoint().await?;
            return Err(CapabilityError::Conflict(
                "a statement failed, the part was rolled back".into(),
            ));
        }
        open.held.command(KEEP_MARK).await.map_err(errors::map)?;
        self.transaction = Transaction::Open(open);
        Ok(())
    }

    pub(crate) async fn rollback_to_savepoint(&mut self) -> CapabilityResult<()> {
        let mut open = self.take()?;
        for command in [UNDO_TO_MARK, KEEP_MARK] {
            open.held.command(command).await.map_err(errors::map)?;
        }
        open.has_failed = false;
        self.transaction = Transaction::Open(open);
        Ok(())
    }

    pub async fn has_store(&self) -> CapabilityResult<bool> {
        match self.host.schema_of(&self.plugin).await {
            Ok(_) => Ok(true),
            Err(CapabilityError::Invalid(_)) => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub(crate) async fn commit_with(
        &mut self,
        scope: &str,
        effects: &Value,
    ) -> CapabilityResult<()> {
        let mut open = self.take()?;
        if !open.has_failed {
            let emitted = sqlx::query(EMIT)
                .bind(scope)
                .bind(effects)
                .execute(&mut *open.held.connection)
                .await;
            if let Err(error) = emitted {
                open.has_failed = true;
                tracing::error!(%error, "the effects of a transaction were refused");
            }
        }
        self.transaction = Transaction::Open(open);
        self.commit().await
    }

    pub async fn rollback(&mut self) -> CapabilityResult<()> {
        match std::mem::replace(&mut self.transaction, Transaction::Lost) {
            Transaction::Open(open) => self.end(open, "ROLLBACK").await,
            Transaction::Lost => {
                self.transaction = Transaction::None;
                Ok(())
            }
            Transaction::None => {
                self.transaction = Transaction::None;
                Err(no_transaction())
            }
        }
    }

    pub async fn close(&mut self) {
        if self.holds_transaction()
            && let Err(error) = self.rollback().await
        {
            tracing::warn!(%error, plugin = %self.plugin, "a transaction was closed, not rolled back");
        }
    }

    pub async fn query(
        &mut self,
        statement: &str,
        parameters: &[SqlValue],
    ) -> CapabilityResult<Rows> {
        let checked = gate::statement(statement)?;
        let arguments = arguments(parameters)?;
        if checked.writes {
            self.host.require_space(&self.plugin, statement).await?;
        }
        let limits = self.host.inner.limits.clone();
        if self.holds_transaction() {
            return self.query_open(statement, arguments, &limits).await;
        }
        self.query_alone(statement, arguments, checked.writes, &limits)
            .await
    }

    async fn query_alone(
        &mut self,
        statement: &str,
        arguments: PgArguments,
        writes: bool,
        limits: &SqlLimits,
    ) -> CapabilityResult<Rows> {
        let mut held = self.host.acquire(&self.plugin, &self.tenant).await?;
        let is_framed = writes || self.read_only;
        if is_framed {
            held.command(self.opening()).await.map_err(errors::map)?;
        }
        match fetch(&mut held.connection, statement, arguments, limits).await {
            Ok(rows) => {
                if is_framed {
                    held.finish("COMMIT").await?;
                } else {
                    held.is_settled = true;
                }
                Ok(rows)
            }
            Err(Failure::Overflow(error)) => Err(error),
            Err(Failure::Database(error)) if held.was_cut_off(&error) => Err(too_large()),
            Err(Failure::Database(error)) => {
                if is_framed {
                    held.finish("ROLLBACK").await?;
                } else {
                    held.is_settled = matches!(error, sqlx::Error::Database(_));
                }
                Err(errors::map(error))
            }
        }
    }

    async fn query_open(
        &mut self,
        statement: &str,
        arguments: PgArguments,
        limits: &SqlLimits,
    ) -> CapabilityResult<Rows> {
        let mut open = self.take()?;
        if open.has_failed {
            self.transaction = Transaction::Open(open);
            return Err(failed_transaction());
        }
        match fetch(&mut open.held.connection, statement, arguments, limits).await {
            Ok(rows) => {
                self.transaction = Transaction::Open(open);
                Ok(rows)
            }
            Err(Failure::Overflow(error)) => Err(error),
            Err(Failure::Database(error)) if open.held.was_cut_off(&error) => Err(too_large()),
            Err(Failure::Database(error)) => {
                open.has_failed = true;
                self.transaction = Transaction::Open(open);
                Err(errors::map(error))
            }
        }
    }
}
