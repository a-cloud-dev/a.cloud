use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use acloud_runtime::{ReadyApps, Waits};
use serde_json::Value;

use crate::component_http::world::{TAIL, World};

const WAITS: Waits = Waits {
    attempt: Duration::from_secs(5),
    pause: Duration::from_millis(200),
    start: Duration::from_millis(300),
    refusal: Duration::from_secs(600),
};
const SOON: Duration = Duration::from_secs(90);

fn hanging_while(busy: &Path, folder: &Path) -> ReadyApps {
    let real = acloud_runtime::compiler_program().expect("the compiler");
    let program = folder.join("compiler");
    let script = format!(
        "#!/bin/sh\nif [ -e {} ]; then exec sleep 600; fi\nexec {}\n",
        busy.display(),
        real.display()
    );
    fs::write(&program, script).expect("a program");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).expect("executable");
    ReadyApps::new(folder.join("apps"), "secret", program).with_waits(WAITS)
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
    let app = world
        .database
        .builder(&[])
        .with_services(move |services| {
            services.instance(ready);
        })
        .create();
    app.boot().await.expect("boot");
    let world = World { app, ..world };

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
