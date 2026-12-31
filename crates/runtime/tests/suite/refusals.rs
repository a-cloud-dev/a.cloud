use std::{
    fs,
    time::{Duration, Instant},
};

use acloud_runtime::*;

use crate::{
    fixtures,
    patience::{SOON, WAITS, apps, noting, runs, started, until},
    ready::{COMPILER, world_with},
    world::World,
};

async fn refused_until_its_pause_is_over(world: &World, id: &str, app: &[u8]) {
    let before = world.runtime.preparations_ended();
    let refused = started(world, id, &[("a", app)]).await;
    assert!(refused[0].is_left_out() && !refused[0].is_preparing());
    until(|| world.runtime.preparations_ended() >= before + 2).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_app_is_tried_three_times_with_longer_pauses_and_then_only_by_an_installation() {
    let around = tempfile::tempdir().unwrap();
    let waits = Waits {
        start: SOON,
        rest: Duration::from_millis(300),
        ..WAITS
    };
    let script = noting(around.path(), "kill -ABRT $$");
    let world = world_with(apps(around.path(), &script).with_waits(waits)).await;
    let app = fixtures::plus("front", 2);
    let mut pauses = Vec::new();

    for (generation, tried) in [("g", 1), ("h", 2)] {
        let since = Instant::now();
        refused_until_its_pause_is_over(&world, generation, &app).await;
        assert_eq!(runs(around.path()), tried);
        pauses.push(since.elapsed());
    }
    assert!(started(&world, "i", &[("a", &app)]).await[0].is_left_out());
    let refused = world.runtime.preparations_ended();
    tokio::time::sleep(waits.rest * 10).await;

    assert!(pauses[0] >= waits.rest, "{pauses:?}");
    assert!(pauses[1] >= waits.rest * 6, "{pauses:?}");
    assert_eq!(world.runtime.preparations_ended(), refused);
    assert!(started(&world, "j", &[("a", &app)]).await[0].is_left_out());
    assert_eq!(runs(around.path()), 3);
    let again = world.prepare("k", &[("a", &app)], &[]).await;
    assert!(matches!(again, Err(Error::Incompatible(_))));
    assert_eq!(runs(around.path()), 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_app_is_reported_again_once_the_refusal_is_forgotten() {
    let around = tempfile::tempdir().unwrap();
    let once = around.path().join("once");
    let script = format!(
        "if mkdir {} 2>/dev/null; then kill -ABRT $$; fi; exec {COMPILER}",
        once.display()
    );
    let waits = Waits {
        start: SOON,
        rest: Duration::from_millis(500),
        ..WAITS
    };
    let world = world_with(apps(around.path(), &script).with_waits(waits)).await;
    let app = fixtures::plus("front", 2);

    refused_until_its_pause_is_over(&world, "g", &app).await;

    assert!(!started(&world, "h", &[("a", &app)]).await[0].is_left_out());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_another_server_has_prepared_starts_although_it_was_refused_here() {
    let around = tempfile::tempdir().unwrap();
    let refusing = around.path().join("refusing");
    fs::write(&refusing, "").unwrap();
    let script = format!(
        "if [ -e {} ]; then kill -ABRT $$; fi; exec {COMPILER}",
        refusing.display()
    );
    let waits = Waits {
        start: SOON,
        ..WAITS
    };
    let here = world_with(apps(around.path(), &script).with_waits(waits)).await;
    let app = fixtures::plus("front", 2);
    let refused = started(&here, "g", &[("a", &app)]).await;
    assert!(refused[0].is_left_out() && !refused[0].is_preparing());
    fs::remove_file(&refusing).unwrap();
    let elsewhere = world_with(apps(around.path(), &script)).await;
    elsewhere.prepare("g", &[("a", &app)], &[]).await.unwrap();

    let next = started(&here, "h", &[("a", &app)]).await;

    assert!(!next[0].is_left_out());
}
