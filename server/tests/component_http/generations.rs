use acloud_core::Cloud;
use acloud_core::testing::aging::age_versions;
use laravel::testing::prelude::*;

use crate::component_http::fixtures::Fixture;
use crate::component_http::world::{self, Digests, TAIL, World};

const FIRST: &str = "front>middle>tail:lamp";
const SECOND: &str = "front>middle>tail2:lamp";

async fn upgraded(world: &World, digests: &Digests, version: &str, fixture: Fixture) -> Digests {
    let next = Digests {
        tail: world.install(TAIL, version, fixture).await,
        ..digests.clone()
    };
    world.approve_chain(&next).await;
    next
}

#[tokio::test(flavor = "multi_thread")]
async fn upgrade_and_rollback_replace_the_serving_generation() {
    let (world, digests) = World::serving().await;
    let next = upgraded(&world, &digests, "1.0.1", Fixture::UpgradedTail).await;
    assert_eq!(world.call("lamp").await, (200, FIRST.to_owned()));

    let (status, body) = world.activate(&next).await;
    assert_eq!(status, 302, "{body}");
    assert_eq!(world.call("lamp").await, (200, SECOND.to_owned()));

    let (status, body) = world.rollback(1).await;
    assert_eq!(status, 302, "{body}");
    assert_eq!(world.call("lamp").await, (200, FIRST.to_owned()));
    let status = world.status().await;
    assert_eq!(status["serving"], status["active"]["generation"]);
    assert_eq!(status["loadedWorkloads"], 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stale_revision_is_a_conflict() {
    let (world, digests) = World::serving().await;
    let body = json!({
        "artifacts": world::artifacts(&digests),
        "expectedRevision": 0,
    });

    let (status, body) = world
        .admin_send("POST", "/admin/plugins/components/activate", body)
        .await;

    assert_eq!(status, 422, "{body}");
    assert!(body.contains("conflict"), "{body}");
    assert_eq!(world.call("lamp").await.0, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_prepare_leaves_the_old_generation_serving() {
    let (world, digests) = World::serving().await;
    let broken = upgraded(&world, &digests, "1.0.2", Fixture::WrongShapeTail).await;

    let (status, body) = world.activate(&broken).await;

    assert_eq!(status, 422, "{body}");
    assert_eq!(world.call("lamp").await, (200, FIRST.to_owned()));
    let status = world.status().await;
    assert_eq!(status["active"]["generation"], 1);
    assert_eq!(status["loadedWorkloads"], 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_process_follows_the_active_generation() {
    let (world, digests) = World::serving().await;
    let second = world.database.process().await;
    let answer = world::call(&second, &world.member, "lamp").await;
    assert_eq!(answer, (200, FIRST.to_owned()));

    let next = upgraded(&world, &digests, "1.0.1", Fixture::UpgradedTail).await;
    let (status, body) = world.activate(&next).await;
    assert_eq!(status, 302, "{body}");

    let answer = world::call(&second, &world.member, "lamp").await;
    assert_eq!(answer, (200, SECOND.to_owned()));
    app::testing::stop_component_runtime(&second)
        .await
        .expect("stop the second process");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unloadable_active_generation_is_reported_and_refuses_calls() {
    let (world, _) = World::serving().await;
    std::fs::remove_dir_all(world.database.blob_directory()).expect("remove the blobs");

    let second = world.database.process().await;

    let (status, _) = world::call(&second, &world.member, "lamp").await;
    assert!(matches!(status, 500 | 503), "{status}");
    let view = world.engine(&second, "").await["runtime"].clone();
    assert!(view["failure"].is_string(), "{view}");
    assert!(view["serving"].is_null(), "{view}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_was_away_takes_the_live_version_after_the_old_ones_went() {
    let (world, digests) = World::serving().await;
    let away = world.database.process().await;
    let answer = world::call(&away, &world.member, "lamp").await;
    assert_eq!(answer, (200, FIRST.to_owned()));
    for (version, fixture) in [
        ("1.0.1", Fixture::UpgradedTail),
        ("1.0.2", Fixture::Tail),
        ("1.0.3", Fixture::UpgradedTail),
    ] {
        let next = upgraded(&world, &digests, version, fixture).await;
        let (status, body) = world.activate(&next).await;
        assert_eq!(status, 302, "{body}");
    }
    let cloud = world.app.resolve::<Cloud>().await;
    age_versions(&cloud.db).await.expect("older");
    world.app.tick("sweep-storage").await.expect("swept");

    let (status, body) = world.rollback(1).await;
    assert_eq!(status, 422, "{body}");
    let back = world::call(&away, &world.member, "lamp").await;
    assert_eq!(back, (200, SECOND.to_owned()));
    let new = world.database.process().await;
    let answer = world::call(&new, &world.member, "lamp").await;
    assert_eq!(answer, (200, SECOND.to_owned()));
    for app in [&away, &new] {
        app::testing::stop_component_runtime(app)
            .await
            .expect("stop the other process");
    }
}
