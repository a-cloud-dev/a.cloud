use laravel::testing::prelude::*;

use crate::fixtures::Fixture;
use crate::world::{self, Digests, TAIL, World};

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
    assert_eq!(status, 200, "{body}");
    assert_eq!(world.call("lamp").await, (200, SECOND.to_owned()));

    let (status, body) = world.rollback(1).await;
    assert_eq!(status, 200, "{body}");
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

    assert_eq!(status, 409, "{body}");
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
    assert_eq!(status, 200, "{body}");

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
    let response = second
        .get("/admin/plugins/components")
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .await;
    let view: serde_json::Value = serde_json::from_str(&response.text()).expect("status json");
    assert!(view["failure"].is_string(), "{view}");
    assert!(view["serving"].is_null(), "{view}");
}
