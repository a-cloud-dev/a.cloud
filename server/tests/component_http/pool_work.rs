use std::collections::BTreeSet;
use std::time::Duration;

use acloud_apps::pools::{place, set_pool};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::servers::{Line, Work};
use acloud_core::testing::aging::{a_server_gone_for, age_servers, age_signs, age_work};
use acloud_core::testing::committed;
use acloud_core::testing::plugin_work::{taken_work, waiting_work, work_errors};
use laravel::Application;
use laravel::testing::prelude::*;

use super::fixtures::Fixture;
use super::platform::{SCHEMA, get, release, served};
use super::work::{BUSY, ONE_JOB, activate, enqueue, enqueue_keyed, install};
use super::world::World;

const NOTES: &str = "notes";
const JOBS: usize = 100;
const LOOKS: usize = 40;

pub(super) async fn joined(app: &Application, pool: &str) {
    joined_with(app, pool, 1).await;
}

pub(super) async fn joined_with(app: &Application, pool: &str, connections: usize) {
    let line = Line {
        version: "0.8.5".to_owned(),
        zone: None,
        store: "s3:all/".to_owned(),
        connections,
        pool: pool.to_owned(),
        work: BTreeSet::from([Work::Apps, Work::Letters, Work::Search, Work::Storage]),
    };
    let cloud = app.resolve::<Cloud>().await;
    cloud.servers.join(line).await.expect("join");
}

pub(super) async fn stays(app: &Application) {
    app.resolve::<Cloud>()
        .await
        .servers
        .stay()
        .await
        .expect("stay");
}

pub(super) async fn in_the_pool(cloud: &Cloud, app: &str) {
    committed(cloud, async |tx| {
        let by = By::System("test");
        set_pool(tx, "talk", 1, &by).await?;
        place(tx, app, Some("talk"), &by).await
    })
    .await
    .expect("a pool");
}

async fn looks(app: &Application) {
    for _ in 0..LOOKS {
        app.tick("plugin-work").await.expect("the tick");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

async fn most_at_once(app: &Application, plugin: &str) -> i64 {
    let cloud = app.resolve::<Cloud>().await;
    let name = cloud.servers.name();
    let mut most = 0;
    for _ in 0..LOOKS {
        app.tick("plugin-work").await.expect("the tick");
        let taken = taken_work(&cloud.db, plugin, &name).await.expect("work");
        most = most.max(taken);
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    most
}

struct Servers {
    world: World,
    digest: String,
    own: Application,
}

impl Servers {
    async fn started(pool: &str) -> Self {
        let world = World::new().await;
        let digest = release(&world, "1.0.0", ONE_JOB, &[SCHEMA]).await;
        served(&world, &digest, &[SCHEMA]).await;
        assert_eq!(get(&world, "notes").await.0, 200);
        let cloud = world.app.resolve::<Cloud>().await;
        in_the_pool(&cloud, NOTES).await;
        let own = world.database.process().await;
        joined(&world.app, "").await;
        joined(&own, pool).await;
        stays(&world.app).await;
        Self { world, digest, own }
    }

    async fn queue(&self, count: usize) {
        enqueue(&self.world, NOTES, &self.digest, "\"lamp\"", count).await;
    }

    async fn waiting(&self) -> i64 {
        let cloud = self.world.app.resolve::<Cloud>().await;
        waiting_work(&cloud.db, NOTES).await.expect("work")
    }

    async fn finishes(&self, app: &Application) {
        let done = async {
            while self.waiting().await > 0 {
                app.tick("plugin-work").await.expect("the tick");
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(60), done)
            .await
            .expect("all jobs are done");
    }

    async fn passes(&self, seconds: i64) {
        let cloud = self.world.app.resolve::<Cloud>().await;
        age_servers(&cloud.db, seconds).await.expect("older");
        age_signs(&cloud.db, seconds).await.expect("older");
    }

    async fn done(&self) -> usize {
        let (status, notes) = get(&self.world, "notes").await;
        assert_eq!(status, 200);
        notes.matches("lamp").count()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_jobs_of_an_app_run_in_its_pool_and_elsewhere_only_when_the_pool_is_gone() {
    let servers = Servers::started("talk").await;
    let general = &servers.world.app;
    servers.queue(JOBS).await;

    looks(general).await;
    assert_eq!(servers.waiting().await, 100, "a general server took jobs");
    servers.finishes(&servers.own).await;
    assert_eq!(servers.done().await, JOBS);

    servers.queue(JOBS).await;
    servers.passes(20).await;
    stays(general).await;
    looks(general).await;
    assert_eq!(servers.waiting().await, 100, "too early");
    servers.passes(11).await;
    stays(general).await;
    servers.finishes(general).await;
    assert_eq!(servers.done().await, 2 * JOBS);

    stays(&servers.own).await;
    stays(general).await;
    servers.queue(JOBS).await;
    looks(general).await;
    assert_eq!(servers.waiting().await, 100, "the pool is back");
    servers.finishes(&servers.own).await;
    assert_eq!(servers.done().await, 3 * JOBS);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_of_an_unknown_pool_takes_no_jobs_and_answers_pages() {
    let servers = Servers::started("tlak").await;
    servers.queue(6).await;

    looks(&servers.own).await;

    assert_eq!(servers.waiting().await, 6);
    let answer = servers
        .own
        .get(format!("/plugins/{NOTES}/api/notes"))
        .acting_as(&servers.world.member)
        .header("x-acloud-zone", "admin")
        .await;
    assert_eq!(answer.status().as_u16(), 200);
    servers.finishes(&servers.world.app).await;
    assert_eq!(servers.done().await, 6);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_of_a_pool_does_the_work_of_all_when_it_is_the_only_one() {
    let servers = Servers::started("tlak").await;
    let cloud = servers.world.app.resolve::<Cloud>().await;
    cloud.servers.leave().await.expect("leave");
    servers.queue(6).await;
    servers.passes(31).await;
    stays(&servers.own).await;

    servers.finishes(&servers.own).await;

    assert_eq!(servers.done().await, 6);
    assert_eq!(
        work_errors(&cloud.db, NOTES).await.expect("errors"),
        [""; 0]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pool_that_lives_but_does_nothing_is_helped_with_what_waits_too_long() {
    let servers = Servers::started("talk").await;
    let general = &servers.world.app;
    let cloud = general.resolve::<Cloud>().await;
    servers.queue(6).await;
    age_work(&cloud.db, 55).await.expect("older");
    looks(general).await;
    assert_eq!(servers.waiting().await, 6, "too early");

    age_work(&cloud.db, 6).await.expect("older");
    servers.queue(3).await;
    looks(general).await;

    assert_eq!(servers.waiting().await, 3, "only what waited too long");
    assert_eq!(servers.done().await, 6);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_job_repeated_under_one_key_is_helped_when_its_pool_does_nothing() {
    let servers = Servers::started("talk").await;
    let general = &servers.world.app;
    let cloud = general.resolve::<Cloud>().await;
    let notes = (NOTES, servers.digest.as_str());
    let again = async || enqueue_keyed(&servers.world, notes, "\"lamp\"", &[Some("week")]).await;
    again().await;
    age_work(&cloud.db, 40).await.expect("older");
    again().await;
    looks(general).await;
    assert_eq!(servers.waiting().await, 1, "too early");

    age_work(&cloud.db, 21).await.expect("older");
    looks(general).await;

    assert_eq!(servers.waiting().await, 0, "nobody helped");
    assert_eq!(servers.done().await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_pool_fills_its_server_and_a_helper_takes_one_job_at_a_time() {
    let world = World::new().await;
    let busy = install(&world, BUSY, Fixture::Hang, ONE_JOB).await;
    let (status, body) = activate(&world, &[(BUSY, busy.as_str())]).await;
    assert_eq!(status, 302, "{body}");
    let cloud = world.app.resolve::<Cloud>().await;
    in_the_pool(&cloud, BUSY).await;
    let own = world.database.process().await;
    joined(&world.app, "").await;
    joined(&own, "talk").await;
    for name in ["server-second", "server-third"] {
        a_server_gone_for(&cloud.db, name, 0)
            .await
            .expect("a server");
    }
    for app in [&world.app, &own] {
        stays(app).await;
    }
    enqueue(&world, BUSY, &busy, "1", 40).await;
    age_work(&cloud.db, 61).await.expect("older");

    let helped = most_at_once(&world.app, BUSY).await;
    let own = most_at_once(&own, BUSY).await;

    assert_eq!((helped, own), (1, 16));
}
