use acloud_core::Cloud;
use acloud_core::testing::aging::age_app_sources;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store::stocked;
use crate::component_http::store_world::{Shelf, release};
use crate::component_http::world::World;

const HOUR: i64 = 3_600;
const OLD: &str = "chain-tail";
const NEW: &str = "chain-middle";

async fn read_after(world: &World, seconds: i64) {
    let cloud = world.app.resolve::<Cloud>().await;
    age_app_sources(&cloud.owner, "fixtures", seconds)
        .await
        .expect("an older reading");
    world.app.tick("app-store").await.expect("the tick");
}

async fn offers(world: &World, app: &str) -> bool {
    let view = world.page("/store", "store/Store", "view").await;
    let apps = view["apps"].as_array().expect("apps");
    apps.iter().any(|one| one["id"] == app)
}

fn publish_both(shelf: &Shelf) {
    shelf.publish(&[
        release(OLD, "1.0.0", Fixture::Tail),
        release(NEW, "1.0.0", Fixture::Middle),
    ]);
}

#[tokio::test]
async fn new_apps_appear_without_anyone_asking_for_them() {
    let (world, shelf) = stocked(&[release(OLD, "1.0.0", Fixture::Tail)]).await;
    publish_both(&shelf);

    read_after(&world, HOUR / 2).await;
    assert!(!offers(&world, NEW).await);

    read_after(&world, HOUR).await;
    assert!(offers(&world, NEW).await);
}
