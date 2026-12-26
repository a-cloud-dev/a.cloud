use std::{fs, path::Path, time::Duration};

use acloud_runtime::*;

use crate::{
    fixtures,
    ready::{COMPILER, program, world_with},
    world::{World, artifact, call},
};

const WAITS: Waits = Waits {
    attempt: Duration::from_secs(3),
    pause: Duration::from_millis(100),
    start: Duration::from_millis(300),
};
const SOON: Duration = Duration::from_secs(60);

fn apps(around: &Path, script: &str) -> ReadyApps {
    let compiler = program(around, &format!("#!/bin/sh\n{script}\n"));
    ReadyApps::new(around.join("apps"), "secret", compiler.into()).with_waits(WAITS)
}

fn hanging_once(around: &Path) -> String {
    let once = around.join("once");
    format!(
        "if mkdir {} 2>/dev/null; then exec sleep 600; fi; exec {COMPILER}",
        once.display()
    )
}

async fn started(world: &World, id: &str, plugins: &[(&str, &[u8])]) -> Vec<PreparedPlugin> {
    let spec = GenerationSpec {
        id: GenerationId::new(id),
        artifacts: plugins
            .iter()
            .map(|(plugin, bytes)| artifact(plugin, bytes))
            .collect(),
        edges: Vec::new(),
        unbound: Vec::new(),
        optional: Vec::new(),
        kept: plugins
            .iter()
            .map(|(plugin, _)| PluginId::new(*plugin))
            .collect(),
    };
    world.runtime.prepare(spec).await.unwrap()
}

async fn preparation_ended(world: &World, before: u64) {
    tokio::time::timeout(SOON, async {
        while world.runtime.preparations_ended() == before {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_that_uses_up_its_processor_time_is_refused_and_remembered() {
    let around = tempfile::tempdir().unwrap();
    let runs = around.path().join("runs");
    let script = format!(
        "echo run >> {}; ulimit -t 1; while :; do :; done",
        runs.display()
    );
    let waits = Waits {
        attempt: SOON,
        ..WAITS
    };
    let world = world_with(apps(around.path(), &script).with_waits(waits)).await;
    let app = fixtures::plus("front", 2);

    for generation in ["g", "h"] {
        let refused = world.prepare(generation, &[("a", &app)], &[]).await;
        assert!(matches!(refused, Err(Error::Incompatible(_))));
    }

    assert_eq!(fs::read_to_string(&runs).unwrap(), "run\n");
    assert_eq!(world.runtime.stats().compiled_in_server, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_leaves_out_an_app_that_takes_long_and_takes_it_in_once_it_is_ready() {
    let around = tempfile::tempdir().unwrap();
    let (slow, quick) = (fixtures::plus("front", 2), fixtures::plus("back", 3));
    let earlier = apps(around.path(), &format!("exec {COMPILER}"));
    let earlier = world_with(earlier).await;
    earlier.prepare("g", &[("b", &quick)], &[]).await.unwrap();
    let world = world_with(apps(around.path(), &hanging_once(around.path()))).await;
    let both: [(&str, &[u8]); 2] = [("a", &slow), ("b", &quick)];
    let before = world.runtime.preparations_ended();

    let first = started(&world, "g", &both).await;

    let states: Vec<_> = first
        .iter()
        .map(|app| (app.plugin.as_str(), app.is_left_out, app.is_preparing))
        .collect();
    assert_eq!(states, [("a", true, true), ("b", false, false)]);
    assert_eq!(world.number(call("g", "b", "back", 40)).await, Ok(43));

    preparation_ended(&world, before).await;
    let next = started(&world, "h", &both).await;

    assert!(next.iter().all(|app| !app.is_left_out && !app.is_preparing));
    assert_eq!(world.number(call("h", "a", "front", 40)).await, Ok(42));
    assert_eq!(world.runtime.stats().compiled_in_server, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_installation_that_runs_out_of_time_is_held_against_no_app() {
    let around = tempfile::tempdir().unwrap();
    let world = world_with(apps(around.path(), &hanging_once(around.path()))).await;
    let app = fixtures::plus("front", 2);
    let before = world.runtime.preparations_ended();

    let postponed = world.prepare("g", &[("a", &app)], &[]).await;

    assert!(matches!(postponed, Err(Error::NotNow(_))));
    preparation_ended(&world, before).await;
    world.prepare("h", &[("a", &app)], &[]).await.unwrap();
    assert_eq!(world.number(call("h", "a", "front", 40)).await, Ok(42));
    assert_eq!(world.runtime.stats().compiled_in_server, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slow_app_whose_code_cannot_be_kept_still_starts() {
    let around = tempfile::tempdir().unwrap();
    let script = hanging_once(around.path());
    fs::write(around.path().join("apps"), "").unwrap();
    let world = world_with(apps(around.path(), &script)).await;
    let app = fixtures::plus("front", 2);
    let before = world.runtime.preparations_ended();

    assert!(started(&world, "g", &[("a", &app)]).await[0].is_preparing);
    preparation_ended(&world, before).await;

    assert!(!started(&world, "h", &[("a", &app)]).await[0].is_left_out);
    assert_eq!(world.runtime.stats().compiled_in_server, 1);
}
