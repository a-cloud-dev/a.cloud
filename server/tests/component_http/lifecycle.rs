use std::sync::atomic::{AtomicBool, Ordering};

use crate::component_http::world::{Database, World};

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_serve_stops_the_engine_and_refuses_a_late_start() {
    let (world, _) = World::serving().await;

    let outcome = app::testing::serve_with_component_runtime(&world.app, async {
        Err::<(), _>(laravel::Error::msg("serving failed"))
    })
    .await;

    assert!(outcome.is_err_and(|error| error.to_string().contains("serving failed")));
    assert_eq!(world.call("lamp").await.0, 503);
    let served = AtomicBool::new(false);
    let late = app::testing::serve_with_component_runtime(&world.app, async {
        served.store(true, Ordering::Relaxed);
        Ok(())
    })
    .await;
    assert!(late.is_err_and(|error| error.to_string().contains("shutting down")));
    assert!(!served.load(Ordering::Relaxed));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_boot_never_serves() {
    let database = Database::unreachable();
    let app = database.unbooted();
    let served = AtomicBool::new(false);

    let outcome = app::testing::serve_with_component_runtime(&app, async {
        served.store(true, Ordering::Relaxed);
        Ok(())
    })
    .await;

    assert!(outcome.is_err());
    assert!(!served.load(Ordering::Relaxed));
}

#[tokio::test(flavor = "multi_thread")]
async fn serving_works_while_no_generation_is_active() {
    let world = World::new().await;

    let outcome = app::testing::serve_with_component_runtime(&world.app, async {
        assert_eq!(world.call("lamp").await.0, 503);
        assert!(world.status().await["active"].is_null());
        Ok(())
    })
    .await;

    assert!(outcome.is_ok());
}
