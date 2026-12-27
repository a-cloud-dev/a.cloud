use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use acloud_runtime::{ReadyApps, Waits};
use serde_json::Value;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Shelf, confirming, release};
use crate::component_http::world::{TAIL, World};
use crate::helpers;

const HEAVY: &str = "heavy";

const WAITS: Waits = Waits {
    attempt: Duration::from_secs(5),
    pause: Duration::from_millis(200),
    start: Duration::from_millis(300),
    rest: Duration::from_secs(600),
};
const SOON: Duration = Duration::from_secs(90);

fn hanging_while(busy: &Path, folder: &Path) -> ReadyApps {
    compiling(folder, busy, "exec sleep 600")
}

fn compiling(folder: &Path, busy: &Path, then: &str) -> ReadyApps {
    let real = helpers::compiler();
    let program = folder.join("compiler");
    let script = format!(
        "#!/bin/sh\nif [ -e {} ]; then {then}; fi\nexec {}\n",
        busy.display(),
        real.display()
    );
    fs::write(&program, script).expect("a program");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).expect("executable");
    ReadyApps::new(folder.join("apps"), "secret", program).with_waits(WAITS)
}

async fn started_again(world: World, ready: ReadyApps) -> World {
    let app = world
        .database
        .builder(&[])
        .with_services(move |services| {
            services.instance(ready);
        })
        .create();
    app.boot().await.expect("boot");
    World { app, ..world }
}

async fn state_of_tail(world: &World) -> Value {
    let shown = world.page("/store", "store/Store", "installations").await;
    shown
        .as_array()
        .and_then(|apps| apps.iter().find(|app| app["id"] == TAIL))
        .map_or(Value::Null, |app| app["state"].clone())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_busy_start_shows_apps_as_being_prepared_and_takes_them_in_by_itself() {
    let (world, _) = World::serving().await;
    let folder = tempfile::tempdir().expect("a folder");
    let busy = folder.path().join("busy");
    fs::write(&busy, "").expect("a file");
    let ready = hanging_while(&busy, folder.path());
    let world = started_again(world, ready).await;

    assert_eq!(world.call("lamp").await.0, 503);
    assert_eq!(state_of_tail(&world).await, "preparing");
    let view = world
        .page("/store?section=installed", "store/Store", "view")
        .await;
    let cards = view["apps"].as_array().expect("apps");
    assert!(
        cards.iter().all(|card| card["needsUpdate"] == false),
        "{view}"
    );

    fs::remove_file(&busy).expect("removed");
    app::testing::keep_plugin_parts(&world.app).await;
    tokio::time::timeout(SOON, async {
        while world.call("lamp").await.0 != 200 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("the apps are taken in");
    assert_eq!(state_of_tail(&world).await, Value::Null);
}

async fn card_that_cannot_start(world: &World, page: &str) -> Value {
    tokio::time::timeout(SOON, async {
        loop {
            let card = world.page(page, "admin/App", "app").await["card"].clone();
            if card["cannotStart"] == true {
                return card;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("the app is tried")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_app_that_could_not_be_started_says_so_and_can_be_tried_again_in_the_store() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[release(HEAVY, "1.0.0", Fixture::Tail)]);
    world.subscribe(&shelf).await;
    world.take_offer(HEAVY).await;
    let folder = tempfile::tempdir().expect("a folder");
    let too_heavy = folder.path().join("too-heavy");
    fs::write(&too_heavy, "").expect("a file");
    let ready = compiling(folder.path(), &too_heavy, "sleep 1; kill -ABRT $$");
    let world = started_again(world, ready).await;
    app::testing::keep_plugin_parts(&world.app).await;
    let page = format!("/admin/apps/{HEAVY}");

    let card = card_that_cannot_start(&world, &page).await;
    assert_eq!(card["needsUpdate"], false, "{card}");
    let offer = world.offer(HEAVY).await;
    let (status, body) = world.take(HEAVY, confirming(&offer)).await;
    assert_eq!(status, 422, "{body}");
    let card = world.page(&page, "admin/App", "app").await["card"].clone();
    assert_eq!(card["cannotStart"], true, "{card}");

    fs::remove_file(&too_heavy).expect("removed");
    world.take_offer(HEAVY).await;
    let card = world.page(&page, "admin/App", "app").await["card"].clone();
    assert_eq!(card["cannotStart"], false, "{card}");
}
