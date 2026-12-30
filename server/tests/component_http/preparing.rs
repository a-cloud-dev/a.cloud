use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::testing::plugin_work::{waiting_work, work_errors};
use acloud_runtime::{ReadyApps, Waits};
use laravel::Application;
use laravel::testing::prelude::*;
use serde_json::json;
use tempfile::TempDir;

use super::fixtures::{self, Fixture};
use super::part_client::{SCANNER, SECOND, Site, WITHDRAWN};
use super::platform::{SCHEMA, get, release as packaged, served};
use super::store_world::{confirming, release};
use super::work::{ONE_JOB, enqueue};
use super::world::{Database, World};
use crate::program::write_program;

const WAITS: Waits = Waits {
    attempt: Duration::from_secs(120),
    pause: Duration::from_millis(200),
    start: Duration::from_secs(1),
    rest: Duration::from_secs(600),
};
const SOON: Duration = Duration::from_secs(90);
const AT_ONCE: Duration = Duration::from_secs(10);
const LONGER_THAN_OTHER_REQUESTS: Duration = Duration::from_secs(32);
const LOOK: Duration = Duration::from_millis(50);
const INSTALLED: &str = "installed";
const COMING: &str = "coming";
const NOTES: &str = "notes";

struct Compiler(TempDir);

impl Compiler {
    fn new() -> Self {
        Self(TempDir::new().expect("a folder"))
    }

    fn file(&self, state: &str, app: Fixture) -> PathBuf {
        let size = fixtures::build(app).expect("the component").len();
        self.0.path().join(format!("{state}-{size}"))
    }

    fn hold(&self, app: Fixture) {
        fs::write(self.file("busy", app), "").expect("a file");
    }

    fn go_on(&self, app: Fixture) {
        fs::remove_file(self.file("busy", app)).expect("removed");
    }

    async fn is_at(&self, app: Fixture) {
        let reached = self.file("reached", app);
        soon(async {
            while !reached.exists() {
                tokio::time::sleep(LOOK).await;
            }
        })
        .await;
    }

    async fn has_finished(&self, app: Fixture) {
        let finished = self.file("finished", app);
        soon(async {
            while !finished.exists() {
                tokio::time::sleep(LOOK).await;
            }
        })
        .await;
    }

    fn apps(&self) -> ReadyApps {
        let folder: &Path = self.0.path();
        let real = crate::helpers::compiler();
        let program = folder.join("compiler");
        let script = format!(
            "#!/bin/sh\n\
             given=$(mktemp {folder}/given.XXXXXX)\n\
             cat > $given\n\
             size=$(($(wc -c < $given)))\n\
             if [ -e {folder}/busy-$size ]; then\n\
             : > {folder}/reached-$size\n\
             while [ -e {folder}/busy-$size ]; do sleep 0.05; done\n\
             fi\n\
             {} \"$@\" < $given\n\
             ended=$?\n\
             : > {folder}/finished-$size\n\
             exit $ended\n",
            real.display(),
            folder = folder.display()
        );
        write_program(&program, &script);
        ReadyApps::new(folder.join("apps"), "secret", program).with_waits(WAITS)
    }

    async fn node(&self, database: &Database, envs: &[(&str, &str)]) -> Application {
        let ready = self.apps();
        let node = database
            .builder(envs)
            .with_services(move |services| {
                services.instance(ready);
            })
            .create();
        node.boot().await.expect("boot");
        node
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn the_port_of_an_app_that_is_ready_late_opens_at_once() {
    let site = Site::open("none").await;
    let compiler = Compiler::new();
    compiler.hold(Fixture::Scanner);
    let node = compiler
        .node(&site.world.database, &[("PLUGIN_PORTS_HOST", SECOND)])
        .await;
    app::testing::keep_plugin_parts(&node).await;
    compiler.is_at(Fixture::Scanner).await;
    tokio::time::sleep(WAITS.start * 2).await;
    assert!(site.is_shut(SECOND).await);

    compiler.go_on(Fixture::Scanner);
    compiler.has_finished(Fixture::Scanner).await;
    is_loaded(&site.world, &node).await;

    let opened = tokio::time::timeout(AT_ONCE, site.connect(SECOND)).await;
    let mut client = opened.expect("the port opens at once");
    assert_eq!(client.ask("echo here").await, "here");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_administrator_is_told_the_truth_about_an_activation_that_takes_long() {
    let compiler = Compiler::new();
    let (world, digests) = World::installed().await;
    world.approve_chain(&digests).await;
    let app = compiler.node(&world.database, &[]).await;
    let world = World { app, ..world };
    compiler.hold(Fixture::Front);
    let going_on = async {
        compiler.is_at(Fixture::Front).await;
        tokio::time::sleep(LONGER_THAN_OTHER_REQUESTS).await;
        compiler.go_on(Fixture::Front);
    };

    let ((status, body), ()) = tokio::join!(world.activate(&digests), going_on);

    assert_eq!(status, 302, "{body}");
    assert_eq!(world.call("lamp").await.0, 200);
}

async fn is_loaded(world: &World, node: &Application) {
    soon(async {
        while world.engine(node, "").await["runtime"]["loadedWorkloads"] == 0 {
            tokio::time::sleep(LOOK).await;
        }
    })
    .await;
}

async fn soon<T>(what: impl Future<Output = T>) -> T {
    tokio::time::timeout(SOON, what).await.expect("soon")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_withdrawn_right_ends_connections_in_time_while_apps_are_being_prepared() {
    let site = Site::open("none").await;
    site.shelf.publish(&[
        site.release("1.0.0", Fixture::Scanner),
        release(INSTALLED, "1.0.0", Fixture::Gallery),
        release(COMING, "1.0.0", Fixture::Tail),
    ]);
    site.world.sync().await;
    let compiler = Compiler::new();
    let earlier = compiler
        .node(&site.world.database, &[("PLUGIN_PORTS_HOST", SECOND)])
        .await;
    app::testing::keep_plugin_parts(&earlier).await;
    drop(site.connect(SECOND).await);
    app::testing::stop_component_runtime(&earlier)
        .await
        .expect("stop");
    site.world.take_offer(INSTALLED).await;
    compiler.hold(Fixture::Gallery);
    let app = compiler
        .node(&site.world.database, &[("PLUGIN_PORTS_HOST", SECOND)])
        .await;
    app::testing::keep_plugin_parts(&app).await;
    let mut client = site.connect(SECOND).await;
    compiler.is_at(Fixture::Gallery).await;
    compiler.hold(Fixture::Tail);

    let wanted = confirming(&site.world.offer(COMING).await);
    let installing = async {
        app.post(format!("/store/apps/{COMING}/install"))
            .acting_as(&site.world.admin)
            .with_session(crate::support::confirmed())
            .header("x-acloud-zone", "admin")
            .header("accept", "application/json")
            .json(wanted)
            .await
    };
    let withdrawing = async {
        compiler.is_at(Fixture::Tail).await;
        compiler.go_on(Fixture::Gallery);
        tokio::time::sleep(Duration::from_secs(1)).await;
        let grant = json!({"plugin": SCANNER, "capability": "inbound-plain",
            "resource": site.port.to_string(), "granted": false});
        site.send("PUT", "/admin/plugins/components/grants", grant)
            .await;
        let is_closed = client.is_closed_within(WITHDRAWN).await;
        compiler.go_on(Fixture::Tail);
        is_closed
    };

    let (_, is_closed) = tokio::join!(installing, withdrawing);

    assert!(is_closed);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn work_waits_for_an_app_that_is_being_prepared_and_loses_no_attempt() {
    let world = World::new().await;
    let digest = packaged(&world, "1.0.0", ONE_JOB, &[SCHEMA]).await;
    served(&world, &digest, &[SCHEMA]).await;
    assert_eq!(get(&world, NOTES).await.0, 200);
    enqueue(&world, NOTES, &digest, "\"lamp\"", 1).await;
    app::testing::stop_component_runtime(&world.app)
        .await
        .expect("stop");
    let compiler = Compiler::new();
    compiler.hold(Fixture::Notes);
    let node = compiler.node(&world.database, &[]).await;
    let cloud = node.resolve::<Cloud>().await;

    for _ in 0..10 {
        node.tick("plugin-work").await.expect("the tick");
        tokio::time::sleep(LOOK).await;
    }

    compiler.is_at(Fixture::Notes).await;
    assert_eq!(waiting_work(&cloud.db, NOTES).await.expect("work"), 1);
    assert_eq!(
        work_errors(&cloud.db, NOTES).await.expect("errors"),
        [""; 0]
    );
    app::testing::keep_plugin_parts(&node).await;
    compiler.go_on(Fixture::Notes);
    soon(async {
        while waiting_work(&cloud.db, NOTES).await.expect("work") > 0 {
            node.tick("plugin-work").await.expect("the tick");
            tokio::time::sleep(LOOK).await;
        }
    })
    .await;
}
