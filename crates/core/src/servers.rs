mod duty;

use duty::Duties;
pub use duty::{Duty, GENERAL, HELP_AFTER_SECONDS, JOBS_OF_A_SERVER, Part, Seen, Work};

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, PoisonError, RwLock};
use std::time::Duration;

use sqlx::{ConnectOptions, Connection, PgConnection, PgPool};
use tokio::sync::Mutex;

pub(crate) use duty::COUNTED_SECONDS;

use crate::connection_room::{accepted, too_many};
use crate::jobs::{Job, NAMESPACE};
use crate::secret::random_token;
use crate::{Error, Result};

const JOINED: &str = "server-";
const APART: &str = "worker-";
const NAME_LENGTH: usize = 16;
const GONE_SECONDS: i64 = 40;
const BEAT_PATIENCE: Duration = Duration::from_secs(4);

const LOCK: &str = "SELECT pg_advisory_xact_lock($1, $2)";
const OTHERS: &str = "SELECT store, connections FROM cloud_servers
    WHERE name <> $1 AND abs(seen_at - extract(epoch FROM now())) < $2";
const SEEN: &str = "INSERT INTO cloud_servers (name, version, zone, store, connections, pool, steady_since, seen_at)
    VALUES ($1, $2, $3, $4, $5, $7, extract(epoch FROM now())::bigint, extract(epoch FROM now())::bigint)
    ON CONFLICT (name) DO UPDATE SET seen_at = excluded.seen_at,
        steady_since = CASE WHEN abs(cloud_servers.seen_at - excluded.seen_at) < $6
            THEN cloud_servers.steady_since ELSE excluded.steady_since END";
const SIGN: &str = "INSERT INTO pool_signs (pool, work, seen_at)
    SELECT $1, work, extract(epoch FROM now())::bigint FROM unnest($2::text[]) AS work
    ON CONFLICT (pool, work) DO UPDATE SET seen_at = excluded.seen_at";
const SIGN_PARTS: &str = "INSERT INTO part_signs (plugin_id, seen_at)
    SELECT plugin_id, extract(epoch FROM now())::bigint FROM app_places
    WHERE pool = $1 AND plugin_id = ANY($2) ORDER BY plugin_id
    ON CONFLICT (plugin_id) DO UPDATE SET seen_at = excluded.seen_at";
const HAS_TABLE: &str = "SELECT to_regclass('public.cloud_servers') IS NOT NULL";
const GONE: &str = "SELECT name FROM cloud_servers
    WHERE abs(seen_at - extract(epoch FROM now())) > $1 AND EXISTS (
        SELECT 1 FROM cloud_servers own
        WHERE own.name = $2 AND own.steady_since <= extract(epoch FROM now()) - $3)";
const FORGET: &str = "DELETE FROM cloud_servers WHERE name = ANY($1)";
const WORK_IS_FREE: &str = "SELECT pg_notify('acloud_plugin_work', '')";
const OTHER_STORE: &str = "another server of this cloud is running and keeps its files elsewhere, \
     so each would miss the files of the other and this one was not started: give all servers the \
     same S3 store with BLOB_BACKEND=s3, or stop the other server first, see docs/services.md";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub version: String,
    pub zone: Option<String>,
    pub store: String,
    pub connections: usize,
    pub pool: String,
    pub work: BTreeSet<Work>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Together {
    pub servers: usize,
    pub connections: usize,
    pub accepted: usize,
}

#[derive(Clone)]
pub struct Servers {
    db: PgPool,
    own: Arc<Own>,
}

struct Own {
    token: String,
    line: OnceLock<Line>,
    is_joined: AtomicBool,
    is_leaving: AtomicBool,
    living: Arc<AtomicUsize>,
    duties: Duties,
    open_parts: RwLock<BTreeSet<String>>,
    heart: Mutex<Option<PgConnection>>,
}

pub fn share_of(living: &AtomicUsize, limit: usize) -> usize {
    limit.div_ceil(living.load(Ordering::Relaxed).max(1)).max(1)
}

async fn others(c: &mut PgConnection, own: &str) -> Result<Vec<(String, i32)>> {
    Ok(sqlx::query_as(OTHERS)
        .bind(own)
        .bind(COUNTED_SECONDS)
        .fetch_all(c)
        .await?)
}

fn sum(lines: &[(String, i32)]) -> usize {
    let each = lines
        .iter()
        .map(|(_, open)| usize::try_from(*open).unwrap_or(0));
    each.sum()
}

pub(crate) async fn connections_of_others(c: &mut PgConnection) -> Result<usize> {
    let has_table: bool = sqlx::query_scalar(HAS_TABLE).fetch_one(&mut *c).await?;
    if !has_table {
        return Ok(0);
    }
    Ok(sum(&others(c, "").await?))
}

impl Servers {
    pub(crate) fn new(db: PgPool) -> Self {
        Self {
            db,
            own: Arc::new(Own {
                token: random_token(NAME_LENGTH),
                line: OnceLock::new(),
                is_joined: AtomicBool::new(false),
                is_leaving: AtomicBool::new(false),
                living: Arc::new(AtomicUsize::new(1)),
                duties: Duties::default(),
                open_parts: RwLock::default(),
                heart: Mutex::new(None),
            }),
        }
    }

    pub fn name(&self) -> String {
        let kind = if self.is_joined() { JOINED } else { APART };
        format!("{kind}{}", self.own.token)
    }

    fn is_joined(&self) -> bool {
        self.own.is_joined.load(Ordering::SeqCst)
    }

    pub fn is_leaving(&self) -> bool {
        self.own.is_leaving.load(Ordering::SeqCst)
    }

    pub fn begin_to_leave(&self) {
        self.own.is_leaving.store(true, Ordering::SeqCst);
    }

    pub fn counter(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.own.living)
    }

    pub fn duty(&self) -> Arc<Duty> {
        self.own.duties.now()
    }

    pub fn has_open(&self, parts: BTreeSet<String>) {
        let open = &self.own.open_parts;
        *open.write().unwrap_or_else(PoisonError::into_inner) = parts;
    }

    fn open_parts(&self) -> Vec<String> {
        let open = &self.own.open_parts;
        let open = open.read().unwrap_or_else(PoisonError::into_inner);
        open.iter().cloned().collect()
    }

    fn follow(&self, line: &Line, seen: Seen) -> usize {
        let living = seen.living();
        self.own.living.store(living, Ordering::Relaxed);
        self.own.duties.set(Duty {
            pool: line.pool.clone(),
            seen,
        });
        living
    }

    pub fn share_of(&self, limit: usize) -> usize {
        share_of(&self.own.living, limit)
    }

    pub fn living(&self) -> usize {
        self.own.living.load(Ordering::Relaxed).max(1)
    }

    pub async fn join(&self, line: Line) -> Result<Together> {
        let name = format!("{JOINED}{}", self.own.token);
        let mut own = self.db.acquire().await?;
        let mut tx = own.begin().await?;
        sqlx::query(LOCK)
            .bind(NAMESPACE)
            .bind(Job::JoiningServers.key())
            .execute(&mut *tx)
            .await?;
        let others = others(&mut tx, &name).await?;
        if others.iter().any(|(store, _)| *store != line.store) {
            return Err(Error::invalid("BLOB_BACKEND", OTHER_STORE));
        }
        let together = Together {
            servers: others.len() + 1,
            connections: sum(&others) + line.connections,
            accepted: accepted(&mut tx).await?,
        };
        if let Some(reason) = too_many(together) {
            return Err(Error::invalid("DB_MAX_CONNECTIONS", reason));
        }
        let seen = seen(&mut tx, &name, (&line, &[])).await?;
        tx.commit().await?;
        self.follow(&line, seen);
        let _ = self.own.line.set(line);
        self.own.is_joined.store(true, Ordering::SeqCst);
        Ok(together)
    }

    pub async fn stay(&self) -> Result<usize> {
        let mut heart = self.own.heart.lock().await;
        let line = self.own.line.get().filter(|_| self.is_joined());
        let Some(line) = line else {
            return Ok(self.living());
        };
        let beat = tokio::time::timeout(BEAT_PATIENCE, self.beat(&mut heart, line));
        let seen = beat.await.map_err(|_| Error::Busy)??;
        Ok(self.follow(line, seen))
    }

    async fn beat(&self, heart: &mut Option<PgConnection>, line: &Line) -> Result<Seen> {
        let name = self.name();
        let open = self.open_parts();
        if let Some(mut c) = heart.take()
            && let Ok(seen) = seen(&mut c, &name, (line, &open)).await
        {
            *heart = Some(c);
            return Ok(seen);
        }
        let mut c = self.db.connect_options().connect().await?;
        let seen = seen(&mut c, &name, (line, &open)).await?;
        *heart = Some(c);
        Ok(seen)
    }

    pub async fn together(&self) -> Result<Together> {
        let mut c = self.db.acquire().await?;
        let all = others(&mut c, "").await?;
        Ok(Together {
            servers: all.len(),
            connections: sum(&all),
            accepted: accepted(&mut c).await?,
        })
    }

    pub async fn gone(&self) -> Result<Vec<String>> {
        Ok(sqlx::query_scalar(GONE)
            .bind(GONE_SECONDS)
            .bind(self.name())
            .bind(COUNTED_SECONDS)
            .fetch_all(&self.db)
            .await?)
    }

    pub async fn forget(&self, gone: &[String]) -> Result<()> {
        sqlx::query(FORGET).bind(gone).execute(&self.db).await?;
        sqlx::query(WORK_IS_FREE).execute(&self.db).await?;
        Ok(())
    }

    pub async fn leave(&self) -> Result<()> {
        let mut heart = self.own.heart.lock().await;
        *heart = None;
        let name = self.name();
        self.own.is_joined.store(false, Ordering::SeqCst);
        self.forget(&[name]).await
    }
}

async fn seen(c: &mut PgConnection, name: &str, (line, open): (&Line, &[String])) -> Result<Seen> {
    write(c, name, line).await?;
    if !open.is_empty() {
        let signing = sqlx::query(SIGN_PARTS).bind(&line.pool).bind(open);
        signing.execute(&mut *c).await?;
    }
    Seen::now(c).await
}

async fn write(c: &mut PgConnection, name: &str, line: &Line) -> Result<()> {
    sqlx::query(SEEN)
        .bind(name)
        .bind(&line.version)
        .bind(&line.zone)
        .bind(&line.store)
        .bind(i32::try_from(line.connections).unwrap_or(i32::MAX))
        .bind(COUNTED_SECONDS)
        .bind(&line.pool)
        .execute(&mut *c)
        .await?;
    let work: Vec<&str> = line.work.iter().map(|work| work.as_str()).collect();
    sqlx::query(SIGN)
        .bind(&line.pool)
        .bind(&work)
        .execute(c)
        .await?;
    Ok(())
}
