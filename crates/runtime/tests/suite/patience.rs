use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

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
    rest: Duration::from_secs(600),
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

async fn refused_until_its_pause_is_over(world: &World, id: &str, app: &[u8]) {
    let before = world.runtime.preparations_ended();
    let refused = started(world, id, &[("a", app)]).await;
    assert!(refused[0].is_left_out() && !refused[0].is_preparing());
    until(|| world.runtime.preparations_ended() >= before + 2).await;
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
        "echo run >> {}; ulimit -S -t 1; while :; do :; done",
        runs.display()
    );
    let waits = Waits {
        attempt: SOON,
        ..WAITS
    };
    let world = world_with(apps(around.path(), &script).with_waits(waits)).await;
    let app = fixtures::plus("front", 2);

    let refused = world.prepare("g", &[("a", &app)], &[]).await;
    assert!(matches!(refused, Err(Error::Incompatible(_))));
    let next = started(&world, "h", &[("a", &app)]).await;

    assert!(next[0].is_left_out() && !next[0].is_preparing());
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
        .map(|app| (app.plugin.as_str(), app.is_left_out(), app.is_preparing()))
        .collect();
    assert_eq!(states, [("a", true, true), ("b", false, false)]);
    assert_eq!(world.number(call("g", "b", "back", 40)).await, Ok(43));

    preparation_ended(&world, before).await;
    let next = started(&world, "h", &both).await;

    assert!(next.iter().all(|app| !app.is_left_out()));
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

    let first = started(&world, "g", &[("a", &app)]).await;
    assert!(first[0].is_preparing());
    preparation_ended(&world, before).await;

    assert!(!started(&world, "h", &[("a", &app)]).await[0].is_left_out());
    assert_eq!(world.runtime.stats().compiled_in_server, 1);
}

fn runs(around: &Path) -> usize {
    let noted = fs::read_to_string(around.join("runs")).unwrap_or_default();
    noted.lines().count()
}

fn noting(around: &Path, then: &str) -> String {
    format!("echo $$ >> {}\n{then}", around.join("runs").display())
}

fn is_running(process: &str) -> bool {
    let state = fs::read_to_string(format!("/proc/{process}/stat")).unwrap_or_default();
    state
        .rsplit(')')
        .next()
        .is_some_and(|rest| !rest.is_empty() && !rest.starts_with(" Z"))
}

async fn until(what: impl Fn() -> bool) {
    tokio::time::timeout(SOON, async {
        while !what() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_whose_helper_the_system_ended_is_not_refused() {
    let around = tempfile::tempdir().unwrap();
    let once = around.path().join("once");
    let script = format!(
        "if mkdir {} 2>/dev/null; then kill -9 $$; fi; exec {COMPILER}",
        once.display()
    );
    let world = world_with(apps(around.path(), &script)).await;
    let app = fixtures::plus("front", 2);

    let disturbed = world.prepare("g", &[("a", &app)], &[]).await;

    assert!(
        matches!(&disturbed, Err(Error::NotNow(reason)) if reason.contains("memory")),
        "{disturbed:?}"
    );
    world.prepare("h", &[("a", &app)], &[]).await.unwrap();
    assert_eq!(world.number(call("h", "a", "front", 40)).await, Ok(42));
    assert_eq!(world.runtime.stats().compiled_in_server, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_prepared_for_an_installation_that_was_given_up() {
    let around = tempfile::tempdir().unwrap();
    let script = noting(around.path(), "exec sleep 600");
    let waits = Waits {
        attempt: Duration::from_millis(300),
        ..WAITS
    };
    let world = world_with(apps(around.path(), &script).with_waits(waits)).await;
    let app = fixtures::plus("front", 2);

    let given_up = world.prepare("g", &[("a", &app)], &[]).await;
    tokio::time::sleep(waits.pause * 10).await;

    assert!(matches!(given_up, Err(Error::NotNow(_))));
    assert_eq!(runs(around.path()), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_helper_ends_with_the_generation_that_wanted_its_app() {
    let around = tempfile::tempdir().unwrap();
    let script = noting(around.path(), "exec sleep 600");
    let waits = Waits {
        attempt: SOON,
        ..WAITS
    };
    let world = world_with(apps(around.path(), &script).with_waits(waits)).await;
    let app = fixtures::plus("front", 2);

    let first = started(&world, "g", &[("a", &app)]).await;
    let next = started(&world, "h", &[("a", &app)]).await;
    let helper = fs::read_to_string(around.path().join("runs")).unwrap();
    let helper = helper.trim();

    drop(first);
    tokio::time::sleep(WAITS.start).await;
    assert!(is_running(helper));
    drop(next);
    until(|| !is_running(helper)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_stays_busy_goes_on_trying_slowly_and_starts_the_app_in_the_end() {
    let around = tempfile::tempdir().unwrap();
    let busy = around.path().join("busy");
    fs::write(&busy, "").unwrap();
    let then = format!(
        "if [ -e {} ]; then kill -TERM $$; fi; exec {COMPILER}",
        busy.display()
    );
    let waits = Waits {
        pause: Duration::from_millis(5),
        start: Duration::ZERO,
        rest: Duration::from_millis(200),
        ..WAITS
    };
    let apps = apps(around.path(), &noting(around.path(), &then));
    let world = world_with(apps.with_waits(waits)).await;
    let app = fixtures::plus("front", 2);

    let first = started(&world, "g", &[("a", &app)]).await;
    until(|| runs(around.path()) > 7).await;
    let early = runs(around.path());
    let since = Instant::now();
    until(|| runs(around.path()) >= early + 4).await;

    assert!(first[0].is_preparing());
    assert!(since.elapsed() >= waits.rest * 3, "{:?}", since.elapsed());
    let before = world.runtime.preparations_ended();
    fs::remove_file(&busy).unwrap();
    preparation_ended(&world, before).await;
    assert!(!started(&world, "h", &[("a", &app)]).await[0].is_left_out());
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
async fn an_app_that_is_ended_three_times_for_its_memory_is_refused() {
    let around = tempfile::tempdir().unwrap();
    let script = noting(around.path(), "kill -9 $$");
    let world = world_with(apps(around.path(), &script)).await;
    let app = fixtures::plus("front", 2);
    let before = world.runtime.preparations_ended();

    let first = started(&world, "g", &[("a", &app)]).await;
    preparation_ended(&world, before).await;
    let next = started(&world, "h", &[("a", &app)]).await;

    assert!(first[0].is_preparing());
    assert!(next[0].is_left_out() && !next[0].is_preparing());
    assert_eq!(runs(around.path()), 3);
    assert_eq!(world.runtime.stats().compiled_in_server, 0);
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

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a container with 400 MB of memory"]
async fn an_app_too_large_for_the_memory_is_refused_and_the_server_goes_on() {
    let around = tempfile::tempdir().unwrap();
    let app = fixtures::costly("front", 200_000);
    let waits = Waits {
        attempt: SOON * 5,
        ..WAITS
    };
    let script = noting(around.path(), &format!("exec {COMPILER}"));
    let world = world_with(apps(around.path(), &script).with_waits(waits)).await;

    let installed = world.prepare("g", &[("a", &app)], &[]).await;
    assert!(
        matches!(&installed, Err(Error::NotNow(reason)) if reason.contains("memory")),
        "{installed:?}"
    );
    let wanted = started(&world, "h", &[("a", &app)]).await;
    until(|| runs(around.path()) == 3).await;
    let before = world.runtime.preparations_ended();
    preparation_ended(&world, before).await;
    let next = started(&world, "i", &[("a", &app)]).await;

    assert!(wanted[0].is_preparing());
    assert!(next[0].is_left_out() && !next[0].is_preparing());
    assert_eq!(runs(around.path()), 3);
}
