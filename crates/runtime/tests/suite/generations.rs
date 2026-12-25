use std::time::Duration;

use crate::{
    fixtures,
    world::{World, artifact, call, digest},
};
use acloud_runtime::*;

const WAIT: Duration = Duration::from_secs(20);

#[tokio::test(flavor = "multi_thread")]
async fn one_digest_compiles_once_under_a_race() {
    let world = World::default().await;
    let a = fixtures::relay("front", &["back"]);
    let b = fixtures::plus("back", 1);

    let handles: Vec<_> = (0..12)
        .map(|generation| {
            let (world, a, b) = (world.clone(), a.clone(), b.clone());
            tokio::spawn(async move {
                let id = generation.to_string();
                world
                    .prepare(&id, &[("a", &a), ("b", &b)], &[("a", "back", "b")])
                    .await
                    .map(|_| ())
            })
        })
        .collect();
    for handle in handles {
        handle.await.unwrap().unwrap();
    }

    let stats = world.runtime.stats();
    assert_eq!((stats.generations, stats.compilations), (12, 2));
    assert_eq!(stats.loaded_workloads, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_prepare_is_not_cached_and_bytes_cannot_be_swapped() {
    let world = World::default().await;
    let good = fixtures::plus("back", 1);
    let mut broken = artifact("a", &good);
    broken.bytes = b"not a component".to_vec().into();
    let spec = |artifact: Artifact| GenerationSpec {
        id: GenerationId::new("g"),
        artifacts: vec![artifact],
        edges: vec![],
        unbound: Vec::new(),
        optional: Vec::new(),
        kept: Vec::new(),
    };

    let failed = world.runtime.prepare(spec(broken)).await;
    world
        .runtime
        .prepare(spec(artifact("a", &good)))
        .await
        .unwrap();
    let mut swapped = artifact("a", &good);
    swapped.bytes = fixtures::plus("back", 2).into();
    let mut again = spec(swapped);
    again.id = GenerationId::new("h");
    let refused = world.runtime.prepare(again).await;

    assert!(matches!(failed, Err(Error::Incompatible(_))), "{failed:?}");
    assert!(
        matches!(refused, Err(Error::Incompatible(_))),
        "{refused:?}"
    );
    assert_eq!(world.number(call("g", "a", "back", 1)).await, Ok(2));
}

async fn assert_last_retire_releases(world: &World, kept: &Probe) {
    let last = GenerationId::new("two");
    world.runtime.retire(&last).await.unwrap();
    assert!(!kept.is_alive());
    assert_eq!(world.runtime.stats().loaded_workloads, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_generations_drains_running_calls_and_releases_workloads() {
    let world = World::default().await;
    let front = fixtures::relay("front", &["back"]);
    let old = fixtures::plus("back", 10);
    let new = fixtures::plus("back", 20);
    let edges = [("a", "back", "b")];
    world
        .prepare("one", &[("a", &front), ("b", &old)], &edges)
        .await
        .unwrap();
    let hold = world.authorizer.hold_consumer("a");
    let running = tokio::spawn({
        let world = world.clone();
        async move { world.number(call("one", "a", "front", 0)).await }
    });
    hold.reached.acquire().await.unwrap().forget();
    world
        .prepare("two", &[("a", &front), ("b", &new)], &edges)
        .await
        .unwrap();
    let kept = world.runtime.probe(&digest("a", &front)).unwrap();
    let gone = world.runtime.probe(&digest("b", &old)).unwrap();

    let retiring = tokio::spawn({
        let world = world.clone();
        async move { world.runtime.retire(&GenerationId::new("one")).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!retiring.is_finished() && gone.is_alive());
    let late = world.number(call("one", "a", "front", 0)).await;
    assert!(matches!(late, Err(Error::Unavailable(_))), "{late:?}");
    hold.release.add_permits(2);

    assert_eq!(running.await.unwrap(), Ok(11));
    tokio::time::timeout(WAIT, retiring)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(!gone.is_alive(), "retired workload is still referenced");
    assert!(kept.is_alive());
    assert_eq!(world.number(call("two", "a", "front", 0)).await, Ok(21));
    assert_eq!(world.runtime.stats().compilations, 3);
    assert_eq!(world.runtime.stats().loaded_workloads, 2);

    assert_last_retire_releases(&world, &kept).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_abandoned_prepare_releases_what_it_loaded() {
    let world = World::default().await;
    let bytes = fixtures::plus("back", 1);
    let task = tokio::spawn({
        let (world, bytes) = (world.clone(), bytes.clone());
        async move { world.prepare("g", &[("a", &bytes)], &[]).await.map(|_| ()) }
    });
    tokio::task::yield_now().await;
    task.abort();
    let finished = task.await;

    if finished.is_ok() {
        world.runtime.retire(&GenerationId::new("g")).await.unwrap();
    }
    assert_eq!(world.runtime.stats().loaded_workloads, 0);
    world.prepare("h", &[("a", &bytes)], &[]).await.unwrap();
    assert_eq!(world.number(call("h", "a", "back", 1)).await, Ok(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_retires_every_generation() {
    let authorizer = std::sync::Arc::new(crate::world::TestAuthorizer::default());
    let audit = std::sync::Arc::new(crate::world::TestAudit::default());
    let runtime = Runtime::start(Limits::default(), authorizer, audit)
        .await
        .unwrap();
    let bytes = fixtures::plus("back", 1);
    let spec = GenerationSpec {
        id: GenerationId::new("g"),
        artifacts: vec![artifact("a", &bytes)],
        edges: vec![],
        unbound: Vec::new(),
        optional: Vec::new(),
        kept: Vec::new(),
    };
    runtime.prepare(spec).await.unwrap();
    let probe = runtime.probe(&digest("a", &bytes)).unwrap();

    runtime.shutdown().await.unwrap();

    assert!(!probe.is_alive());
}
