use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use acloud_core::capabilities::sql::{SqlHost, SqlLimits};
use acloud_core::capabilities::{CapabilityError, Invocation};
use acloud_core::testing::plugin_store::drop_roles;
use sqlx::{Connection, PgConnection, PgPool};

use crate::memory::{PlainVault, invocation, roles_of};

const MOST: usize = 2;
const LEAVING: usize = 1;

async fn open(db: &PgPool) -> usize {
    let found: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity a JOIN plugin_sql_logins l ON l.role_name = a.usename",
    )
    .fetch_one(db)
    .await
    .unwrap();
    usize::try_from(found).unwrap()
}

fn of(tenant: usize) -> Invocation {
    Invocation {
        tenant: format!("tenant{tenant}"),
        ..invocation()
    }
}

async fn sessions_so_far(db: &PgPool) -> i64 {
    tokio::time::sleep(Duration::from_secs(2)).await;
    sqlx::query_scalar("SELECT sessions FROM pg_stat_database WHERE datname = current_database()")
        .fetch_one(db)
        .await
        .unwrap()
}

async fn write(host: SqlHost, tenant: usize) -> Duration {
    write_slowly(host, tenant, Duration::ZERO).await
}

async fn write_slowly(host: SqlHost, tenant: usize, pause: Duration) -> Duration {
    let mut session = host.session(&of(tenant));
    let asked = Instant::now();
    session.begin().await.unwrap();
    let waited = asked.elapsed();
    tokio::time::sleep(pause).await;
    session
        .query("INSERT INTO notes (title) VALUES ('kept')", &[])
        .await
        .unwrap();
    session.commit().await.unwrap();
    waited
}

struct Place {
    instance: crate::server_login::Instance,
    host: SqlHost,
}

impl Place {
    async fn with(limits: SqlLimits) -> Self {
        let instance = crate::server_login::instance().await;
        drop(crate::memory::host(&instance.cloud).await);
        let host = SqlHost::new(&instance.cloud, Arc::new(PlainVault), limits);
        Self { instance, host }
    }

    async fn leave(self) {
        let roles = roles_of(&self.instance.cloud.db).await;
        drop(self);
        let base = std::env::var("DATABASE_URL").unwrap();
        drop_roles(&mut PgConnection::connect(&base).await.unwrap(), &roles).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn all_plugins_together_keep_only_so_many_connections_and_give_them_back() {
    let place = Place::with(SqlLimits {
        max_open: MOST,
        idle_timeout: Duration::from_secs(1),
        ..SqlLimits::default()
    })
    .await;
    let db = place.instance.cloud.db.clone();
    let writers: Vec<_> = (0..40)
        .map(|turn| tokio::spawn(write(place.host.clone(), turn % 8)))
        .collect();

    let mut most = 0;
    while !writers.iter().all(tokio::task::JoinHandle::is_finished) {
        most = most.max(open(&db).await);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    for writer in writers {
        writer.await.unwrap();
    }
    assert!((1..=MOST + LEAVING).contains(&most), "{most}");
    tokio::time::timeout(Duration::from_secs(20), async {
        while open(&db).await > 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    place.leave().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_is_refused_while_places_turn_over() {
    let patience = Duration::from_secs(1);
    let place = Place::with(SqlLimits {
        max_open: 1,
        acquire_timeout: patience,
        ..SqlLimits::default()
    })
    .await;
    let pause = Duration::from_millis(150);

    let writers: Vec<_> = (0..20)
        .map(|_| tokio::spawn(write_slowly(place.host.clone(), 0, pause)))
        .collect();

    let mut longest = Duration::ZERO;
    for writer in writers {
        longest = longest.max(writer.await.unwrap());
    }
    assert!(longest > patience * 2, "{longest:?}");
    place.leave().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn who_waits_for_a_place_that_never_comes_is_told_so() {
    let place = Place::with(SqlLimits {
        max_open: 1,
        acquire_timeout: Duration::from_millis(500),
        ..SqlLimits::default()
    })
    .await;
    let mut holding = place.host.session(&of(0));
    holding.begin().await.unwrap();

    let mut waiting = place.host.session(&of(1));
    let refused = waiting.begin().await;

    assert!(
        matches!(refused, Err(CapabilityError::Limit(_))),
        "{refused:?}"
    );
    holding.commit().await.unwrap();
    waiting.begin().await.unwrap();
    waiting.commit().await.unwrap();
    drop((holding, waiting));
    place.leave().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_that_comes_again_and_again_overtakes_nobody() {
    let limits = SqlLimits {
        max_open: 1,
        ..SqlLimits::default()
    };
    let turns = limits.connections_per_login as usize;
    let place = Place::with(limits).await;
    write(place.host.clone(), 1).await;
    let written = Arc::new(AtomicUsize::new(0));
    let is_over = Arc::new(AtomicBool::new(false));
    let greedy: Vec<_> = (0..turns * 3)
        .map(|_| {
            let (host, written, is_over) = (place.host.clone(), written.clone(), is_over.clone());
            tokio::spawn(async move {
                while !is_over.load(Ordering::Relaxed) {
                    write(host.clone(), 0).await;
                    written.fetch_add(1, Ordering::Relaxed);
                }
            })
        })
        .collect();

    for _ in 0..5 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let before = written.load(Ordering::Relaxed);
        write(place.host.clone(), 1).await;
        let overtaking = written.load(Ordering::Relaxed) - before;
        assert!(overtaking <= turns + 2, "{overtaking}");
    }

    is_over.store(true, Ordering::Relaxed);
    for writer in greedy {
        writer.await.unwrap();
    }
    place.leave().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures how long writers wait for a place"]
async fn how_long_writers_wait() {
    for (places, writers) in [(2, 40), (8, 40), (8, 400)] {
        let place = Place::with(SqlLimits {
            max_open: places,
            ..SqlLimits::default()
        })
        .await;
        for plugin in 0..8 {
            write(place.host.clone(), plugin).await;
        }
        let sessions = sessions_so_far(&place.instance.cloud.db).await;
        let begun = Instant::now();
        let running: Vec<_> = (0..writers)
            .map(|turn| tokio::spawn(write(place.host.clone(), turn % 8)))
            .collect();
        let mut waits = Vec::new();
        let mut refused = 0;
        for writer in running {
            match writer.await {
                Ok(waited) => waits.push(waited),
                Err(_) => refused += 1,
            }
        }
        let took = begun.elapsed();
        waits.sort();
        let opened = sessions_so_far(&place.instance.cloud.db).await - sessions;
        println!(
            "{writers} writers, {places} places: middle {:?}, longest {:?}, all {took:?}, refused {refused}, opened {opened}",
            waits[waits.len() / 2],
            waits[waits.len() - 1],
        );
        place.leave().await;
    }
}
