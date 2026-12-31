use std::time::{Duration, Instant};

use acloud_base::rights::{Settlement, settle_newest};
use acloud_core::{Cloud, users::NewUser};
use acloud_rights::{Actor, Rights, Verdict, Who};
use sqlx::{PgPool, postgres::PgPoolOptions};

use crate::support::{Chain, SCOPE, STORE, TestResult, World, chain, world};

const ZONE: &str = "vpn";
const PAST_THE_LEASE: Duration = Duration::from_secs(4);
const POOL: u32 = 5;
const MANY_RENEWALS: u32 = 44;
const BETWEEN_LOOKS: Duration = Duration::from_millis(500);
const PROMPTLY: Duration = Duration::from_secs(10);
const WAITING: &str = "SELECT count(*) FROM pg_stat_activity
    WHERE datname = current_database() AND wait_event_type = 'Lock'
      AND query LIKE 'WITH current AS%'";
const WAITING_FOR_NODES: &str = "SELECT count(*) FROM pg_stat_activity
    WHERE datname = current_database() AND wait_event_type = 'Lock'
      AND query LIKE '%FROM plugin_rights_nodes%'";

pub struct Stage {
    pub world: World,
    pub chain: Chain,
    pub user: i64,
}

pub async fn staged(db: PgPool) -> TestResult<Stage> {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let user = world
        .cloud
        .users
        .create(
            &acloud_core::iam::By::System("test"),
            NewUser {
                username: "ada".into(),
                display_name: "Ada".into(),
                email: None,
                password: "correct horse battery staple".into(),
                is_admin: false,
                quota_bytes: None,
            },
        )
        .await?
        .id;
    Ok(Stage { world, chain, user })
}

impl Stage {
    pub fn actor(&self) -> Actor<'_> {
        Actor {
            scope: SCOPE,
            generation: 1,
            who: Who::Person(Some(self.user)),
            zone: ZONE,
        }
    }

    async fn allowed(&self, rights: &Rights) -> TestResult<bool> {
        let verdict = rights.hop(&self.actor(), "middle", STORE).await?;
        Ok(matches!(verdict, Verdict::Allowed(_)))
    }
}

pub async fn leased(rights: &Rights) -> TestResult {
    let started = Instant::now();
    while rights.leased_revision().is_none() {
        assert!(started.elapsed() < Duration::from_secs(20), "no lease");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Ok(())
}

#[sqlx::test]
async fn a_revoked_edge_is_refused_as_soon_as_the_revocation_returned(db: PgPool) -> TestResult {
    let stage = staged(db).await?;
    let rights = stage.world.cloud.rights();
    leased(&rights).await?;
    assert!(stage.allowed(&rights).await?);

    stage.world.revoke(&stage.chain.store).await?;
    settle_newest(&stage.world.db).await?;

    assert!(!stage.allowed(&rights).await?);
    assert_eq!(rights.database_checks(), 0);
    Ok(())
}

#[sqlx::test]
async fn every_node_has_the_revocation_when_the_request_returns(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    let other = PgPoolOptions::new()
        .connect_with((*db.connect_options()).clone())
        .await?;
    let dir = tempfile::tempdir()?;
    let second = Cloud::with_pool(other, dir.path())?;
    let nodes = [stage.world.cloud.rights(), second.rights()];
    for node in &nodes {
        leased(node).await?;
        assert!(stage.allowed(node).await?);
    }

    stage.world.revoke(&stage.chain.store).await?;
    settle_newest(&stage.world.db).await?;

    for node in &nodes {
        assert!(!stage.allowed(node).await?);
    }
    Ok(())
}

#[sqlx::test]
async fn a_change_made_in_plain_sql_counts_too(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    let rights = stage.world.cloud.rights();
    leased(&rights).await?;
    assert!(stage.allowed(&rights).await?);

    sqlx::query("UPDATE users SET is_disabled = TRUE WHERE id = $1")
        .bind(stage.user)
        .execute(&db)
        .await?;
    settle_newest(&stage.world.db).await?;

    assert!(!stage.allowed(&rights).await?);
    assert_eq!(rights.database_checks(), 0);
    Ok(())
}

#[sqlx::test]
async fn a_cut_notification_channel_keeps_no_revoked_right(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    let rights = stage.world.cloud.rights();
    leased(&rights).await?;
    let cut: i64 = sqlx::query_scalar(
        "SELECT count(*) FILTER (WHERE pg_terminate_backend(pid)) FROM pg_stat_activity
         WHERE datname = current_database() AND query ILIKE 'LISTEN%acloud_plugin_rights%'",
    )
    .fetch_one(&db)
    .await?;
    assert!(cut >= 1);

    stage.world.revoke(&stage.chain.store).await?;
    settle_newest(&stage.world.db).await?;

    assert!(!stage.allowed(&rights).await?);
    Ok(())
}

#[sqlx::test]
async fn an_expired_lease_asks_the_database(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    let rights = stage.world.cloud.rights();
    leased(&rights).await?;
    let mut stalled = db.begin().await?;
    sqlx::query("LOCK TABLE plugin_rights_nodes IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *stalled)
        .await?;

    tokio::time::sleep(PAST_THE_LEASE).await;

    assert_eq!(rights.leased_revision(), None);
    assert!(stage.allowed(&rights).await?);
    stage.world.revoke(&stage.chain.store).await?;
    assert!(!stage.allowed(&rights).await?);
    assert_eq!(rights.database_checks(), 2);
    stalled.rollback().await?;
    Ok(())
}

#[sqlx::test]
async fn renewals_held_up_by_a_lock_keep_no_connections(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    let own = PgPoolOptions::new()
        .max_connections(POOL)
        .acquire_timeout(PROMPTLY)
        .connect_with((*db.connect_options()).clone())
        .await?;
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(own.clone(), dir.path())?;
    let rights = cloud.rights();
    leased(&rights).await?;
    let mut stalled = db.begin().await?;
    sqlx::query("LOCK TABLE plugin_rights_nodes IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *stalled)
        .await?;

    let (mut most_waiting, mut most_in_use) = (0, 0);
    for _ in 0..MANY_RENEWALS {
        tokio::time::sleep(BETWEEN_LOOKS).await;
        let waiting: i64 = sqlx::query_scalar(WAITING).fetch_one(&db).await?;
        most_waiting = most_waiting.max(waiting);
        most_in_use = most_in_use.max(own.size() as usize - own.num_idle());
    }

    assert!(most_waiting <= 1, "{most_waiting} renewals wait at once");
    assert!(
        most_in_use <= 1,
        "{most_in_use} connections are in use at once"
    );
    assert_eq!(rights.leased_revision(), None);
    let answered = tokio::time::timeout(PROMPTLY, stage.allowed(&rights)).await??;
    assert!(answered);
    stalled.rollback().await?;
    leased(&rights).await?;
    Ok(())
}

#[sqlx::test]
async fn changes_held_up_by_a_lock_leave_nothing_waiting(db: PgPool) -> TestResult {
    let _stage = staged(db.clone()).await?;
    let own = PgPoolOptions::new()
        .max_connections(POOL)
        .connect_with((*db.connect_options()).clone())
        .await?;
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(own.clone(), dir.path())?;
    let mut stalled = db.begin().await?;
    sqlx::query("LOCK TABLE plugin_rights_nodes IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *stalled)
        .await?;

    let changes: Vec<_> = (0..POOL)
        .map(|_| {
            let db = cloud.db.clone();
            tokio::spawn(async move { settle_newest(&db).await })
        })
        .collect();
    for change in changes {
        assert_eq!(change.await??, Settlement::RanOut);
    }
    tokio::time::sleep(PAST_THE_LEASE).await;

    let waiting: i64 = sqlx::query_scalar(WAITING_FOR_NODES).fetch_one(&db).await?;
    assert_eq!(waiting, 0);
    assert_eq!(own.size() as usize - own.num_idle(), 0);
    stalled.rollback().await?;
    Ok(())
}

#[sqlx::test]
async fn an_unreachable_database_ends_in_denial(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    let own = PgPoolOptions::new()
        .connect_with((*db.connect_options()).clone())
        .await?;
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(own.clone(), dir.path())?;
    let rights = cloud.rights();
    leased(&rights).await?;

    own.close().await;
    tokio::time::sleep(PAST_THE_LEASE).await;

    assert!(stage.allowed(&rights).await.is_err());
    Ok(())
}

#[sqlx::test]
async fn a_dead_node_delays_the_request_for_one_lease_only(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    sqlx::query("INSERT INTO plugin_rights_nodes (node, revision) VALUES ('gone', 1)")
        .execute(&db)
        .await?;
    stage.world.revoke(&stage.chain.store).await?;

    let started = Instant::now();
    let settled = settle_newest(&stage.world.db).await?;

    assert!(started.elapsed() >= PAST_THE_LEASE);
    assert_eq!(settled, Settlement::RanOut);
    while started.elapsed() < PAST_THE_LEASE * 2 {
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM plugin_rights_nodes")
            .fetch_one(&db)
            .await?;
        if left == 0 {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the dead node is still waited for");
}

#[sqlx::test]
async fn a_node_that_ended_its_lease_is_not_waited_for(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    let rights = stage.world.cloud.rights();
    leased(&rights).await?;

    rights.end_lease().await;

    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM plugin_rights_nodes")
        .fetch_one(&db)
        .await?;
    assert_eq!(left, 0);
    assert_eq!(rights.leased_revision(), None);
    assert!(stage.allowed(&rights).await?);
    stage.world.revoke(&stage.chain.store).await?;
    assert_eq!(settle_newest(&stage.world.db).await?, Settlement::Confirmed);
    assert!(!stage.allowed(&rights).await?);
    Ok(())
}

#[sqlx::test]
async fn a_node_that_cannot_confirm_is_reported_and_denies_without_its_lease(
    db: PgPool,
) -> TestResult {
    let stage = staged(db.clone()).await?;
    let own = PgPoolOptions::new()
        .max_connections(8)
        .acquire_timeout(Duration::from_secs(1))
        .connect_with((*db.connect_options()).clone())
        .await?;
    let dir = tempfile::tempdir()?;
    let cloud = Cloud::with_pool(own.clone(), dir.path())?;
    let cut_off = cloud.rights();
    leased(&cut_off).await?;
    let mut taken = Vec::new();
    while let Ok(connection) = own.acquire().await {
        taken.push(connection);
    }
    stage.world.revoke(&stage.chain.store).await?;

    let db = stage.world.db.clone();
    let request = tokio::spawn(async move { settle_newest(&db).await });
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!request.is_finished());
    let settled = request.await??;

    assert_eq!(settled, Settlement::RanOut);
    assert_eq!(cut_off.leased_revision(), None);
    assert!(stage.allowed(&cut_off).await.is_err());
    drop(taken);
    leased(&cut_off).await?;
    assert!(!stage.allowed(&cut_off).await?);
    Ok(())
}

#[sqlx::test]
async fn a_node_stopped_inside_a_transaction_holds_no_request_up(db: PgPool) -> TestResult {
    let stage = staged(db.clone()).await?;
    sqlx::query("INSERT INTO plugin_rights_nodes (node, revision) VALUES ('paused', 1)")
        .execute(&db)
        .await?;
    let mut paused = db.begin().await?;
    sqlx::query("UPDATE plugin_rights_nodes SET revision = 1 WHERE node = 'paused'")
        .execute(&mut *paused)
        .await?;
    stage.world.revoke(&stage.chain.store).await?;

    let settling = settle_newest(&stage.world.db);
    let settled = tokio::time::timeout(PAST_THE_LEASE * 2, settling).await??;

    assert_eq!(settled, Settlement::RanOut);
    paused.rollback().await?;
    Ok(())
}

#[sqlx::test]
async fn a_settlement_that_fails_answers_only_after_the_lease(db: PgPool) -> TestResult {
    let stage = staged(db).await?;
    sqlx::query("ALTER TABLE plugin_rights_nodes RENAME TO plugin_rights_nodes_gone")
        .execute(&stage.world.db)
        .await?;
    let started = Instant::now();

    let settled = settle_newest(&stage.world.db).await?;

    assert_eq!(settled, Settlement::RanOut);
    assert!(started.elapsed() >= Duration::from_secs(4));
    Ok(())
}
