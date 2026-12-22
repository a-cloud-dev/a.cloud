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

const EMIT: &str = "SELECT acloud_plugin_host.emit($1, $2)";

pub(super) struct Held {
    pub(super) connection: PoolConnection<Postgres>,
    pub(super) is_settled: bool,
    pub(super) bounded: Arc<Bounded>,
    pub(super) trips_before: usize,
    pub(super) _permit: OwnedSemaphorePermit,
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

pub struct SqlSession {
    host: SqlHost,
    plugin: String,
    tenant: String,
    open: Option<Open>,
}

impl SqlHost {
    pub fn session(&self, invocation: &Invocation) -> SqlSession {
        SqlSession {
            host: self.clone(),
            plugin: invocation.plugin.clone(),
            tenant: invocation.tenant.clone(),
            open: None,
        }
    }
}

fn no_transaction() -> CapabilityError {
    CapabilityError::Invalid("no transaction is open".into())
}

impl SqlSession {
    pub fn holds_transaction(&self) -> bool {
        self.open.is_some()
    }

    pub async fn begin(&mut self) -> CapabilityResult<()> {
        if self.open.is_some() {
            return Err(CapabilityError::Invalid(
                "a transaction is already open".into(),
            ));
        }
        let mut held = self.host.acquire(&self.plugin, &self.tenant).await?;
        held.command("BEGIN").await.map_err(errors::map)?;
        self.open = Some(Open {
            held,
            has_failed: false,
        });
        Ok(())
    }

    pub async fn commit(&mut self) -> CapabilityResult<()> {
        let open = self.open.take().ok_or_else(no_transaction)?;
        if open.has_failed {
            open.held.finish("ROLLBACK").await?;
            return Err(CapabilityError::Conflict(
                "a statement failed, the transaction was rolled back".into(),
            ));
        }
        open.held.finish("COMMIT").await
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
        let open = self.open.as_mut().ok_or_else(no_transaction)?;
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
        self.commit().await
    }

    pub async fn rollback(&mut self) -> CapabilityResult<()> {
        let open = self.open.take().ok_or_else(no_transaction)?;
        open.held.finish("ROLLBACK").await
    }

    pub async fn close(&mut self) {
        if self.open.is_some()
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
        match self.open.take() {
            Some(open) => self.query_open(open, statement, arguments, &limits).await,
            None => {
                self.query_alone(statement, arguments, checked.writes, &limits)
                    .await
            }
        }
    }

    async fn query_alone(
        &mut self,
        statement: &str,
        arguments: PgArguments,
        writes: bool,
        limits: &SqlLimits,
    ) -> CapabilityResult<Rows> {
        let mut held = self.host.acquire(&self.plugin, &self.tenant).await?;
        if writes {
            held.command("BEGIN").await.map_err(errors::map)?;
        }
        match fetch(&mut held.connection, statement, arguments, limits).await {
            Ok(rows) => {
                if writes {
                    held.finish("COMMIT").await?;
                } else {
                    held.is_settled = true;
                }
                Ok(rows)
            }
            Err(Failure::Overflow(error)) => Err(error),
            Err(Failure::Database(error)) if held.was_cut_off(&error) => Err(too_large()),
            Err(Failure::Database(error)) => {
                if writes {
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
        mut open: Open,
        statement: &str,
        arguments: PgArguments,
        limits: &SqlLimits,
    ) -> CapabilityResult<Rows> {
        if open.has_failed {
            self.open = Some(open);
            return Err(CapabilityError::Conflict(
                "the transaction failed, roll it back".into(),
            ));
        }
        match fetch(&mut open.held.connection, statement, arguments, limits).await {
            Ok(rows) => {
                self.open = Some(open);
                Ok(rows)
            }
            Err(Failure::Overflow(error)) => Err(error),
            Err(Failure::Database(error)) if open.held.was_cut_off(&error) => Err(too_large()),
            Err(Failure::Database(error)) => {
                open.has_failed = true;
                self.open = Some(open);
                Err(errors::map(error))
            }
        }
    }
}
