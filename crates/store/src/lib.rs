mod allow;
mod backup;
mod bounded;
mod connect;
mod error;
mod forget;
mod gate;
mod lexer;
mod migrate;
mod names;
mod plan;
mod pool;
mod previous;
mod roles;
mod run;
mod session;
mod turns;
mod values;
mod verify;

pub use backup::{Checked, TableEntry, check, dump, restore};
pub use error::{Error, Result};
pub use forget::forget;
pub use plan::{Migration, Plan};
pub use roles::lock_app;
pub use session::{Mode, Session};
pub use values::{Column, ColumnType, Rows, Value};

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use acloud_base::rights::{Kept, Proof};
use sqlx::PgPool;

use names::StoreName;

const HAS_STORE: &str = "SELECT EXISTS (SELECT 1 FROM plugin_sql_schemas WHERE plugin_id = $1)";

#[derive(Debug, thiserror::Error)]
#[error("the stored secret cannot be sealed or opened")]
pub struct VaultError;

pub trait SecretVault: Send + Sync + 'static {
    fn seal(&self, plain: &str) -> Result<String, VaultError>;
    fn open(&self, sealed: &str) -> Result<String, VaultError>;
}

#[derive(Debug, Clone)]
pub struct Limits {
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

impl Default for Limits {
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
    limits: Limits,
    pools: Mutex<HashMap<(String, String), Login>>,
    active: turns::Queue,
    opening: tokio::sync::Mutex<()>,
    sizes: Mutex<HashMap<String, (Instant, i64)>>,
    roomy: Mutex<BTreeMap<String, usize>>,
}

#[derive(Clone)]
pub struct Stores {
    inner: Arc<Inner>,
    names: Kept<HashMap<String, StoreName>>,
}

#[derive(Clone)]
struct Login {
    pool: PgPool,
    bounded: Arc<bounded::Bounded>,
    turns: turns::Queue,
    used: Arc<Mutex<Instant>>,
}

impl Limits {
    fn exchange_bytes(&self) -> usize {
        self.max_result_bytes.saturating_mul(8) + 1024 * 1024
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Stores {
    pub fn new(db: PgPool, owner: PgPool, vault: Arc<dyn SecretVault>, limits: Limits) -> Self {
        Self {
            inner: Arc::new(Inner {
                active: turns::Queue::of(limits.max_open),
                opening: tokio::sync::Mutex::default(),
                db,
                owner,
                vault,
                limits,
                pools: Mutex::default(),
                sizes: Mutex::default(),
                roomy: Mutex::default(),
            }),
            names: Kept::under(Proof::default()),
        }
    }

    #[must_use]
    pub fn under(&self, proof: Proof) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            names: Kept::under(proof),
        }
    }

    pub fn give_places(&self, roomy: BTreeMap<String, usize>) {
        let usual = self.inner.limits.connections_per_login as usize;
        let pools = locked(&self.inner.pools);
        for ((app, _), login) in &*pools {
            login.turns.resize(*roomy.get(app).unwrap_or(&usual));
        }
        *locked(&self.inner.roomy) = roomy;
    }

    fn places_of(&self, app: &str) -> usize {
        let usual = self.inner.limits.connections_per_login as usize;
        *locked(&self.inner.roomy).get(app).unwrap_or(&usual)
    }

    #[cfg(feature = "testing")]
    pub fn open_connections(&self, plugin: &str, tenant: &str) -> (u32, usize) {
        locked(&self.inner.pools)
            .get(&(plugin.to_owned(), tenant.to_owned()))
            .map_or((0, 0), |login| (login.pool.size(), login.pool.num_idle()))
    }

    pub async fn exists(&self, app: &str) -> Result<bool> {
        Ok(sqlx::query_scalar(HAS_STORE)
            .bind(app)
            .fetch_one(&self.inner.db)
            .await?)
    }

    pub async fn close(&self, app: &str) {
        let dropped: Vec<Login> = {
            let mut pools = locked(&self.inner.pools);
            let keys: Vec<_> = pools
                .keys()
                .filter(|(owner, _)| owner == app)
                .cloned()
                .collect();
            keys.iter().filter_map(|key| pools.remove(key)).collect()
        };
        for login in dropped {
            login.pool.close().await;
        }
        locked(&self.inner.sizes).remove(app);
    }
}
