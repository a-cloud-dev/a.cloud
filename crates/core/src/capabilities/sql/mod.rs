mod allow;
mod backup;
mod bounded;
mod connect;
mod errors;
mod gate;
mod lexer;
mod migrate;
mod names;
mod pool;
mod previous;
mod purge;
mod release;
mod roles;
mod run;
mod session;
mod turns;
mod values;
mod verify;

pub use backup::{check_plugin_tables, dump_plugin_tables, restore_plugin_tables};
pub use migrate::{Migration, check_migrations};
#[cfg(feature = "testing")]
pub(crate) use purge::APP_DATA;
pub(crate) use roles::lock_plugin;
pub use session::SqlSession;
pub use values::{Column, ColumnType, Rows, SqlValue};

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use sqlx::PgPool;

use crate::Cloud;

#[derive(Debug, thiserror::Error)]
#[error("the stored secret cannot be sealed or opened")]
pub struct VaultError;

pub trait SecretVault: Send + Sync + 'static {
    fn seal(&self, plain: &str) -> Result<String, VaultError>;
    fn open(&self, sealed: &str) -> Result<String, VaultError>;
}

#[derive(Debug, Clone)]
pub struct SqlLimits {
    pub connections_per_login: u32,
    pub max_open: usize,
    pub statement_timeout: Duration,
    pub lock_timeout: Duration,
    pub idle_in_transaction_timeout: Duration,
    pub idle_timeout: Duration,
    pub acquire_timeout: Duration,
    pub migration_timeout: Duration,
    pub work_memory_kib: u32,
    pub temp_file_kib: u32,
    pub max_rows: usize,
    pub max_result_bytes: usize,
    pub max_stored_bytes: i64,
    pub size_check_interval: Duration,
}

impl Default for SqlLimits {
    fn default() -> Self {
        Self {
            connections_per_login: 4,
            max_open: 8,
            statement_timeout: Duration::from_secs(10),
            lock_timeout: Duration::from_secs(3),
            idle_in_transaction_timeout: Duration::from_secs(15),
            idle_timeout: Duration::from_secs(30),
            acquire_timeout: Duration::from_secs(5),
            migration_timeout: Duration::from_secs(120),
            work_memory_kib: 4096,
            temp_file_kib: 64 * 1024,
            max_rows: 5000,
            max_result_bytes: 512 * 1024,
            max_stored_bytes: 1024 * 1024 * 1024,
            size_check_interval: Duration::from_secs(5),
        }
    }
}

struct Inner {
    db: PgPool,
    owner: PgPool,
    vault: Arc<dyn SecretVault>,
    limits: SqlLimits,
    pools: Mutex<HashMap<(String, String), Login>>,
    active: turns::Queue,
    opening: tokio::sync::Mutex<()>,
    sizes: Mutex<HashMap<String, (Instant, i64)>>,
}

#[derive(Clone)]
pub struct SqlHost {
    inner: Arc<Inner>,
}

#[derive(Clone)]
struct Login {
    pool: PgPool,
    bounded: Arc<bounded::Bounded>,
    turns: turns::Queue,
    used: Arc<Mutex<Instant>>,
}

impl SqlLimits {
    fn exchange_bytes(&self) -> usize {
        self.max_result_bytes.saturating_mul(8) + 1024 * 1024
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl SqlHost {
    pub fn new(cloud: &Cloud, vault: Arc<dyn SecretVault>, limits: SqlLimits) -> Self {
        Self {
            inner: Arc::new(Inner {
                active: turns::Queue::of(limits.max_open),
                opening: tokio::sync::Mutex::default(),
                db: cloud.db.clone(),
                owner: cloud.owner.clone(),
                vault,
                limits,
                pools: Mutex::default(),
                sizes: Mutex::default(),
            }),
        }
    }

    pub fn open_connections(&self, plugin: &str, tenant: &str) -> (u32, usize) {
        locked(&self.inner.pools)
            .get(&(plugin.to_owned(), tenant.to_owned()))
            .map_or((0, 0), |login| (login.pool.size(), login.pool.num_idle()))
    }

    async fn forget(&self, plugin: &str) {
        let dropped: Vec<Login> = {
            let mut pools = locked(&self.inner.pools);
            let keys: Vec<_> = pools
                .keys()
                .filter(|(owner, _)| owner == plugin)
                .cloned()
                .collect();
            keys.iter().filter_map(|key| pools.remove(key)).collect()
        };
        for login in dropped {
            login.pool.close().await;
        }
        locked(&self.inner.sizes).remove(plugin);
    }
}
