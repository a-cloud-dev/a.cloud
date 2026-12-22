use std::time::{Duration, Instant};

use futures_util::future::join_all;

use crate::component_http::world::{self, World};
use crate::support;

const USERS: usize = 8;
const CALLS_EACH: usize = 6;

async fn running(world: &World) -> u64 {
    world.status().await["runningCalls"]
        .as_u64()
        .expect("running calls")
}

#[tokio::test(flavor = "multi_thread")]
async fn many_users_in_parallel_leave_no_store_behind() {
    let (world, _) = World::serving().await;
    let mut users = Vec::new();
    for number in 0..USERS {
        users.push(support::member(&world.app, &format!("user-{number}"), false).await);
    }

    let app = &world.app;
    let calls = users.iter().flat_map(|user| {
        (0..CALLS_EACH).map(move |number| async move {
            (
                number,
                world::call(app, user, &format!("item-{number}")).await,
            )
        })
    });
    for (number, answer) in join_all(calls).await {
        let expected = format!("front>middle>tail:item-{number}");
        assert_eq!(answer, (200, expected));
    }

    let status = world.status().await;
    assert_eq!(status["runningCalls"], 0);
    assert_eq!(status["liveStores"], 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_request_cancels_the_call() {
    let (world, _) = World::serving().await;
    let started = Instant::now();
    assert_eq!(world.call("spin").await.0, 502);
    let full = started.elapsed();

    let dropped = tokio::time::timeout(full / 5, world.call("spin")).await;
    let cancelled = Instant::now();

    assert!(dropped.is_err());
    while running(&world).await != 0 {
        assert!(cancelled.elapsed() < full / 2, "the call kept running");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_drains_running_calls_and_refuses_late_ones() {
    let (world, _) = World::serving().await;
    let call = world.call("spin");
    let stop = async {
        while running(&world).await == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        app::testing::stop_component_runtime(&world.app)
            .await
            .expect("stop");
        Instant::now()
    };
    let answered = async { (call.await, Instant::now()) };

    let (((status, _), answered_at), stopped_at) = tokio::join!(answered, stop);

    assert_eq!(status, 502);
    assert!(answered_at <= stopped_at);
    assert_eq!(world.call("lamp").await.0, 503);
    app::testing::stop_component_runtime(&world.app)
        .await
        .expect("stopping again is harmless");
}
