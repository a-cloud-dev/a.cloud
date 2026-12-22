use std::sync::Arc;
use std::time::Instant;

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Executor, PgPool};

use super::bounded::Bounded;
use super::session::Held;
use super::{Login, SqlHost, errors, locked};
use crate::capabilities::{CapabilityError, CapabilityResult};

const SESSION: &str = "SELECT set_config(name, value, false) FROM unnest($1::text[], $2::text[])
    AS wanted (name, value)";

const SIZE: &str = "SELECT coalesce(sum(pg_total_relation_size(c.oid)), 0)::int8
    FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
    JOIN plugin_sql_schemas s ON s.schema_name = n.nspname
    WHERE s.plugin_id = $1 AND c.relkind IN ('r', 'S')";

const STORE: &str = "SELECT s.schema_name, s.authority IS NOT DISTINCT FROM p.authority
    FROM plugin_sql_schemas s
    LEFT JOIN plugin_component_publishers p ON p.plugin_id = s.plugin_id
    WHERE s.plugin_id = $1";

impl SqlHost {
    pub(super) async fn schema_of(&self, plugin: &str) -> CapabilityResult<String> {
        let found: Option<(String, bool)> = sqlx::query_as(STORE)
            .bind(plugin)
            .fetch_optional(&self.inner.admin)
            .await?;
        match found {
            Some((schema, true)) => Ok(schema),
            Some((_, false)) => Err(CapabilityError::Denied),
            None => Err(CapabilityError::Invalid("the plugin has no store".into())),
        }
    }

    pub(super) async fn acquire(&self, plugin: &str, tenant: &str) -> CapabilityResult<Held> {
        let permit = tokio::time::timeout(
            self.inner.limits.acquire_timeout,
            self.inner.active.clone().acquire_owned(),
        )
        .await
        .map_err(|_| CapabilityError::Limit("no database connection is free".into()))?
        .map_err(|_| CapabilityError::Unavailable)?;
        let login = self.login(plugin, tenant).await?;
        let trips_before = login.bounded.trips();
        let connection = login.pool.acquire().await.map_err(errors::map)?;
        Ok(Held {
            bounded: login.bounded,
            trips_before,
            connection,
            is_settled: false,
            _permit: permit,
        })
    }

    async fn login(&self, plugin: &str, tenant: &str) -> CapabilityResult<Login> {
        let schema = self.schema_of(plugin).await?;
        let key = (plugin.to_owned(), tenant.to_owned());
        if let Some(login) = locked(&self.inner.pools).get(&key) {
            return Ok(login.clone());
        }
        let (role, password) = self.ensure_login(plugin, tenant).await?;
        let options = PgConnectOptions::clone(&self.inner.admin.connect_options())
            .username(&role)
            .password(&password);
        let (bounded, options) = self.bounded(options)?;
        let login = Login {
            pool: self.open_pool(options, schema),
            bounded: Arc::new(bounded),
        };
        Ok(locked(&self.inner.pools)
            .entry(key)
            .or_insert(login)
            .clone())
    }

    pub(super) fn bounded(
        &self,
        options: PgConnectOptions,
    ) -> CapabilityResult<(Bounded, PgConnectOptions)> {
        Bounded::start(options, self.inner.limits.exchange_bytes()).map_err(|error| {
            tracing::error!(%error, "the database relay cannot start");
            CapabilityError::Unavailable
        })
    }

    fn open_pool(&self, options: PgConnectOptions, schema: String) -> PgPool {
        let limits = &self.inner.limits;
        let millis = |duration: std::time::Duration| duration.as_millis().to_string();
        let settings: Vec<(&str, String)> = vec![
            ("search_path", format!("\"{schema}\"")),
            ("statement_timeout", millis(limits.statement_timeout)),
            ("lock_timeout", millis(limits.lock_timeout)),
            (
                "idle_in_transaction_session_timeout",
                millis(limits.idle_in_transaction_timeout),
            ),
            ("work_mem", format!("{}kB", limits.work_memory_kib)),
            ("TimeZone", "UTC".into()),
            ("standard_conforming_strings", "on".into()),
            ("client_connection_check_interval", "1000".into()),
        ];
        let (names, values): (Vec<String>, Vec<String>) = settings
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .unzip();
        PgPoolOptions::new()
            .max_connections(limits.connections_per_login)
            .min_connections(0)
            .idle_timeout(limits.idle_timeout)
            .acquire_timeout(limits.acquire_timeout)
            .after_connect(move |connection, _| {
                let (names, values) = (names.clone(), values.clone());
                Box::pin(async move {
                    let query = sqlx::query(SESSION).bind(names).bind(values);
                    connection.execute(query).await?;
                    Ok(())
                })
            })
            .connect_lazy_with(options)
    }

    pub(super) async fn require_space(
        &self,
        plugin: &str,
        statement: &str,
    ) -> CapabilityResult<()> {
        let grows = statement
            .split(|c: char| !c.is_ascii_alphabetic())
            .any(|word| {
                ["insert", "update", "merge"]
                    .iter()
                    .any(|verb| word.eq_ignore_ascii_case(verb))
            });
        if !grows {
            return Ok(());
        }
        let limits = &self.inner.limits;
        let cached = locked(&self.inner.sizes)
            .get(plugin)
            .filter(|(at, _)| at.elapsed() < limits.size_check_interval)
            .map(|(_, bytes)| *bytes);
        let bytes = match cached {
            Some(bytes) => bytes,
            None => {
                let bytes: i64 = sqlx::query_scalar(SIZE)
                    .bind(plugin)
                    .fetch_one(&self.inner.admin)
                    .await?;
                locked(&self.inner.sizes).insert(plugin.to_owned(), (Instant::now(), bytes));
                bytes
            }
        };
        if bytes > limits.max_stored_bytes {
            return Err(CapabilityError::Limit("the plugin store is full".into()));
        }
        Ok(())
    }
}
