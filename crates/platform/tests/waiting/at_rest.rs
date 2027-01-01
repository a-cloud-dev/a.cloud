use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use acloud_core::servers::{Duty, Seen};
use acloud_platform::testing::outside::host;
use acloud_platform::{Claim, Fetches, Host, WorkRest};
use acloud_rights::Error as CapabilityError;
use serde_json::json;
use sqlx::PgPool;
use tokio::task::JoinHandle;

use crate::statements::{assert_statements_are_counted, count_statements, statements_so_far};
use crate::support::{SCOPE, Spec, TestResult, World, spec, world};

const SECOND: i64 = 1_000_000;
const QUARTER: i64 = 15 * 60 * SECOND;
const MINUTE_OF_TICKS: i64 = 60;
const NAMES: [&str; 7] = ["one", "two", "three", "four", "five", "six", "seven"];
const PATIENCE: Duration = Duration::from_secs(10);

struct Server {
    capabilities: Host,
    rest: Arc<WorkRest>,
    fetches: Fetches,
    following: JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.following.abort();
    }
}

fn now() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(since.as_micros()).unwrap_or(i64::MAX)
}

impl Server {
    async fn started(world: &World, rest: WorkRest) -> Self {
        let capabilities = host(&world.cloud);
        let rest = Arc::new(rest);
        let following = tokio::spawn({
            let (rest, capabilities) = (rest.clone(), capabilities.clone());
            async move { rest.follow(&capabilities.work).await }
        });
        let server = Self {
            capabilities,
            rest,
            fetches: Fetches::default(),
            following,
        };
        until(async || server.rest.is_listening()).await;
        server
    }

    async fn look(&self, at: i64, taken: &mut Vec<String>) -> Result<(), CapabilityError> {
        self.capabilities.prepare_work(SCOPE, at).await?;
        let claim = Claim {
            by: "worker-test",
            now: at,
            running: &BTreeMap::new(),
            per_plugin: 100,
            limit: 100,
            helped: self.fetches.helped(),
        };
        let found = self.capabilities.work.claim(SCOPE, claim).await?;
        taken.extend(found.into_iter().map(|one| one.plugin));
        Ok(())
    }

    async fn tick(&self, at: i64) -> Vec<String> {
        let mut taken = Vec::new();
        let look = self.look(at, &mut taken);
        let watched = (&self.capabilities.work, &self.capabilities.gifts);
        let turned = self
            .rest
            .turn(watched, (SCOPE, at, &self.fetches), look)
            .await;
        assert!(turned.is_ok(), "{turned:?}");
        taken
    }

    async fn settled(&self, at: i64) {
        for _ in 0..10 {
            self.tick(at).await;
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

async fn until(is_done: impl AsyncFn() -> bool) {
    let waiting = async {
        while !is_done().await {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let waited = tokio::time::timeout(PATIENCE, waiting).await;
    assert!(waited.is_ok(), "it never happened");
}

async fn taken_soon(server: &Server, at: i64) -> Vec<String> {
    let waiting = async {
        loop {
            let taken = server.tick(at).await;
            if !taken.is_empty() {
                return taken;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let waited = tokio::time::timeout(PATIENCE, waiting).await;
    waited.unwrap_or_default()
}

fn scheduled(plugin: &'static str) -> Spec {
    spec(plugin).manifest(json!({ "jobs": [
        { "name": "sweep", "every": "15m" },
        { "name": "report", "every": "1d" },
    ] }))
}

async fn with_apps(db: &PgPool, count: usize) -> TestResult<World> {
    let world = world(db.clone())?;
    let mut apps = Vec::new();
    for plugin in &NAMES[..count] {
        apps.push(world.stage(scheduled(plugin)).await?);
    }
    world.activate(&apps.iter().collect::<Vec<_>>()).await?;
    Ok(world)
}

async fn queue(db: &PgPool, plugin: &str, run_at: i64) -> TestResult {
    let effects = json!([{
        "kind": "job", "name": "sweep", "key": null,
        "payload": { "input": "" }, "run_at": run_at,
    }]);
    sqlx::query("SELECT acloud_plugin_host.put($1, $2, $2, $3)")
        .bind(plugin)
        .bind(SCOPE)
        .bind(effects)
        .execute(db)
        .await?;
    Ok(())
}

async fn statements_of_a_minute_at_rest(db: &PgPool, apps: usize) -> TestResult<u64> {
    count_statements();
    let world = with_apps(db, apps).await?;
    let server = Server::started(&world, WorkRest::default()).await;
    let start = now();
    server.settled(start).await;
    assert_statements_are_counted(db).await?;
    let before = statements_so_far();
    for second in 1..=MINUTE_OF_TICKS {
        assert!(server.tick(start + second * SECOND).await.is_empty());
    }
    let asked = statements_so_far() - before;
    assert_statements_are_counted(db).await?;
    Ok(asked)
}

#[sqlx::test(migrations = "../core/migrations")]
async fn one_app_at_rest_asks_the_database_nothing(db: PgPool) -> TestResult {
    assert_eq!(statements_of_a_minute_at_rest(&db, 1).await?, 0);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn seven_apps_at_rest_ask_no_more_than_one(db: PgPool) -> TestResult {
    assert_eq!(statements_of_a_minute_at_rest(&db, 7).await?, 0);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_schedule_runs_when_it_is_due_and_on_one_server_only(db: PgPool) -> TestResult {
    let world = with_apps(&db, 1).await?;
    let first = Server::started(&world, WorkRest::default()).await;
    let second = Server::started(&world, WorkRest::default()).await;
    let start = now();
    first.settled(start).await;
    second.settled(start).await;

    let early = start + QUARTER - SECOND;
    assert!(first.tick(early).await.is_empty());
    assert!(second.tick(early).await.is_empty());

    let due = start + QUARTER;
    let (one, other) = tokio::join!(first.tick(due), second.tick(due));
    assert_eq!([one, other].concat(), ["one"]);
    first.settled(due).await;
    assert!(second.tick(due + SECOND).await.is_empty());
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn new_work_wakes_every_server(db: PgPool) -> TestResult {
    let world = with_apps(&db, 1).await?;
    let server = Server::started(&world, WorkRest::default()).await;
    server.settled(now()).await;

    queue(&db, "one", now()).await?;
    assert_eq!(taken_soon(&server, now()).await, ["one"]);

    let later = now() + 60 * SECOND;
    queue(&db, "one", later).await?;
    server.settled(now()).await;
    assert!(server.tick(later - SECOND).await.is_empty());
    assert_eq!(server.tick(later).await, ["one"]);
    Ok(())
}

fn fetching_in(pool: &str) -> Fetches {
    let signs = ["", "talk"].map(|pool| (pool.to_owned(), "apps".to_owned()));
    let apps = ["one".to_owned()].into();
    Fetches::of(&Duty {
        pool: pool.to_owned(),
        seen: Seen {
            signs: signs.into(),
            pools: [("talk".to_owned(), apps)].into(),
            ..Seen::default()
        },
    })
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_general_server_rests_until_the_work_of_a_pool_waits_too_long(db: PgPool) -> TestResult {
    let world = with_apps(&db, 1).await?;
    let mut general = Server::started(&world, WorkRest::default()).await;
    general.fetches = fetching_in("");
    let start = now();
    general.settled(start).await;
    queue(&db, "one", start).await?;
    general.settled(start).await;

    count_statements();
    assert_statements_are_counted(&db).await?;
    let before = statements_so_far();
    for second in 1..60 {
        assert!(general.tick(start + second * SECOND).await.is_empty());
    }
    assert_eq!(statements_so_far() - before, 0);

    assert_eq!(general.tick(start + 60 * SECOND).await, ["one"]);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_server_of_a_pool_wakes_for_its_apps_and_not_for_others(db: PgPool) -> TestResult {
    let world = with_apps(&db, 2).await?;
    let mut own = Server::started(&world, WorkRest::default()).await;
    own.fetches = fetching_in("talk");
    let start = now();
    own.settled(start).await;
    for (app, seconds) in [("two", 10), ("one", 20)] {
        queue(&db, app, start + seconds * SECOND).await?;
    }
    own.tick(start).await;
    own.settled(start).await;

    count_statements();
    assert_statements_are_counted(&db).await?;
    let before = statements_so_far();
    assert!(own.tick(start + 15 * SECOND).await.is_empty());
    assert_eq!(statements_so_far() - before, 0, "it woke for another app");
    assert!(
        own.tick(start + 20 * SECOND)
            .await
            .contains(&"one".to_owned())
    );
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn an_app_that_comes_wakes_the_server(db: PgPool) -> TestResult {
    let world = world(db.clone())?;
    let server = Server::started(&world, WorkRest::default()).await;
    server.settled(now()).await;

    let app = world.stage(scheduled("one")).await?;
    world.activate(&[&app]).await?;

    until(async || {
        server.tick(now()).await;
        let known: i64 = sqlx::query_scalar("SELECT count(*) FROM plugin_job_schedules")
            .fetch_one(&db)
            .await
            .unwrap();
        known == 2
    })
    .await;
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn work_of_a_server_that_died_goes_to_another(db: PgPool) -> TestResult {
    let world = with_apps(&db, 1).await?;
    let dying = Server::started(&world, WorkRest::default()).await;
    queue(&db, "one", now()).await?;
    let start = now();
    assert_eq!(taken_soon(&dying, start).await, ["one"]);
    drop(dying);

    let other = Server::started(&world, WorkRest::default()).await;
    other.settled(start).await;
    assert!(other.tick(start + 119 * SECOND).await.is_empty());
    assert_eq!(other.tick(start + 121 * SECOND).await, ["one"]);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_lost_notice_costs_one_rest_and_not_the_work(db: PgPool) -> TestResult {
    let world = with_apps(&db, 1).await?;
    let rest = WorkRest::at_most(Duration::from_secs(2));
    let server = Server::started(&world, rest).await;
    server.settled(now()).await;
    sqlx::query("ALTER TABLE plugin_work DISABLE TRIGGER plugin_work_wakes_the_servers")
        .execute(&db)
        .await?;

    queue(&db, "one", now()).await?;

    assert_eq!(taken_soon(&server, now()).await, ["one"]);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_server_that_cannot_hear_keeps_looking(db: PgPool) -> TestResult {
    let world = with_apps(&db, 1).await?;
    let deaf = Server {
        capabilities: host(&world.cloud),
        rest: Arc::default(),
        fetches: Fetches::default(),
        following: tokio::spawn(async {}),
    };
    deaf.settled(now()).await;

    queue(&db, "one", now()).await?;

    assert_eq!(deaf.tick(now()).await, ["one"]);
    Ok(())
}
