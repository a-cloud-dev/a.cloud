use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::testing::plugin_work::{waiting_work, work_errors};
use laravel::testing::prelude::*;

use super::platform::{SCHEMA, get, release, served};
use super::work::{ONE_JOB, enqueue};
use super::world::World;

const NOTES: &str = "notes";
const JOBS: usize = 6;

#[tokio::test(flavor = "multi_thread")]
async fn jobs_due_before_the_first_visit_after_a_start_run_on_time() {
    let world = World::new().await;
    let digest = release(&world, "1.0.0", ONE_JOB, &[SCHEMA]).await;
    served(&world, &digest, &[SCHEMA]).await;
    assert_eq!(get(&world, "notes").await.0, 200);
    enqueue(&world, NOTES, &digest, "\"lamp\"", JOBS).await;
    app::testing::stop_component_runtime(&world.app)
        .await
        .expect("stop");

    let started = world.database.process().await;
    let cloud = started.resolve::<Cloud>().await;
    let all_done = async {
        while waiting_work(&cloud.db, NOTES).await.expect("work") > 0 {
            started.tick("plugin-work").await.expect("the tick");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let outcome = tokio::time::timeout(Duration::from_secs(20), all_done).await;

    assert_eq!(
        work_errors(&cloud.db, NOTES).await.expect("errors"),
        [""; 0]
    );
    assert!(outcome.is_ok(), "the jobs still wait");
    let response = started
        .get(format!("/plugins/{NOTES}/api/notes"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    assert_eq!(response.text().matches("lamp").count(), JOBS);
}
