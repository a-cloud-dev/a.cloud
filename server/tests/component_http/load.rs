use std::time::Instant;

use acloud_engine::Engine;
use futures_util::future::join_all;

use crate::component_http::world::{self, World};
use crate::support;

const USERS: usize = 8;
const CALLS_EACH: usize = 6;
const ATTEMPTS: usize = 5;

async fn running(world: &World) -> usize {
    let engine = world.app.resolve::<Engine>().await;
    engine.status().await.expect("a status").stats.running_calls
}

async fn seen_running(world: &World) {
    while running(world).await == 0 {}
}

async fn spinning(world: &World) -> impl Future<Output = (u16, String)> {
    let mut seen = None;
    for _ in 0..ATTEMPTS {
        let mut call = Box::pin(world.call("spin"));
        let is_running = tokio::select! {
            () = seen_running(world) => true,
            _ = &mut call => false,
        };
        if is_running {
            seen = Some(call);
            break;
        }
    }
    seen.expect("the spinning call ended every time before it was seen running")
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
    assert_eq!(world.call("spin").await.0, 502);
    let started = Instant::now();
    assert_eq!(world.call("spin").await.0, 502);
    let full = started.elapsed();

    drop(spinning(&world).await);
    let cancelled = Instant::now();

    let asked = loop {
        let asked = cancelled.elapsed();
        if running(&world).await == 0 {
            break asked;
        }
    };
    assert!(asked < full / 2, "the call kept running");
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_drains_running_calls_and_refuses_late_ones() {
    let (world, _) = World::serving().await;
    let call = spinning(&world).await;
    let stop = async {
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
