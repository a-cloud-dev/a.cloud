use std::sync::{Arc, Mutex};
use std::time::Instant;

use sqlx::postgres::PgConnectOptions;
use sqlx::{Executor, PgPool};

use crate::bounded::Bounded;
use crate::names::StoreName;
use crate::turns::Queue;
use crate::{Error, Result};
use crate::{Login, Stores, locked};

const SESSION: &str = "SELECT set_config(name, value, false) FROM unnest($1::text[], $2::text[])
    AS wanted (name, value)";

const SIZE: &str = "SELECT coalesce(sum(pg_total_relation_size(c.oid)), 0)::int8
    FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
    JOIN plugin_sql_schemas s ON s.schema_name = n.nspname
    WHERE s.plugin_id = $1 AND c.relkind IN ('r', 'S')";

const STORES: &str = "SELECT s.plugin_id, s.schema_name,
    s.authority IS NOT DISTINCT FROM p.authority
    FROM plugin_sql_schemas s
    LEFT JOIN plugin_component_publishers p ON p.plugin_id = s.plugin_id";

impl Stores {
    pub(crate) async fn schema_of(&self, plugin: &str) -> Result<StoreName> {
        let kept = self.names.current();
        if let Some(schema) = kept.and_then(|names| names.get(plugin).cloned()) {
            return Ok(schema);
        }
        let asked = self.names.moment();
        let stores: Vec<(String, StoreName, bool)> =
            sqlx::query_as(STORES).fetch_all(&self.inner.db).await?;
        let found = stores
            .iter()
            .find(|(owner, ..)| owner == plugin)
            .map(|(_, schema, is_own)| is_own.then(|| schema.clone()).ok_or(Error::Denied));
        let names = stores
            .into_iter()
            .filter(|(.., is_own)| *is_own)
            .map(|(owner, schema, _)| (owner, schema))
            .collect();
        self.names.keep(asked, &Arc::new(names));
        found.unwrap_or_else(|| Err(Error::Invalid("the plugin has no store".into())))
    }

    pub(crate) async fn login(&self, plugin: &str, tenant: &str) -> Result<Login> {
        let schema = self.schema_of(plugin).await?;
        let key = (plugin.to_owned(), tenant.to_owned());
        if let Some(login) = locked(&self.inner.pools).get(&key) {
            return Ok(login.clone());
        }
        let (role, password) = self.ensure_login(plugin, tenant).await?;
        let options = PgConnectOptions::clone(&self.inner.db.connect_options())
            .username(role.as_str())
            .password(&password);
        let (bounded, options) = self.bounded(options)?;
        let login = Login {
            pool: self.open_pool(options, schema),
            bounded: Arc::new(bounded),
            turns: Queue::of(self.inner.limits.connections_per_login as usize),
            used: Arc::new(Mutex::new(Instant::now())),
        };
        let mut pools = locked(&self.inner.pools);
        login.turns.resize(self.places_of(plugin));
        Ok(pools.entry(key).or_insert(login).clone())
    }

    pub(crate) fn bounded(&self, options: PgConnectOptions) -> Result<(Bounded, PgConnectOptions)> {
        Bounded::start(options, self.inner.limits.exchange_bytes()).map_err(|error| {
            tracing::error!(%error, "the database relay cannot start");
            Error::Unavailable
        })
    }

    fn open_pool(&self, options: PgConnectOptions, schema: StoreName) -> PgPool {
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
        let open = u32::try_from(limits.max_open).unwrap_or(u32::MAX);
        acloud_base::pool::options()
            .max_connections(limits.connections_per_login.max(open))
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

    pub(crate) async fn require_space(&self, plugin: &str, statement: &str) -> Result<()> {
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
                    .fetch_one(&self.inner.db)
                    .await?;
                locked(&self.inner.sizes).insert(plugin.to_owned(), (Instant::now(), bytes));
                bytes
            }
        };
        if bytes > limits.max_stored_bytes {
            return Err(Error::Limit("the plugin store is full".into()));
        }
        Ok(())
    }
}
