use acloud_core::Cloud;
use acloud_core::capabilities::secrets;
use acloud_core::testing::plugin_store::put_key;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Shelf, release};
use crate::component_http::world::World;

const PLUGIN: &str = "chain-tail";

async fn installed_with_a_key() -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[release(PLUGIN, "1.0.0", Fixture::Tail)]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    let cloud = world.app.resolve::<Cloud>().await;
    put_key(&cloud.db, PLUGIN, "letters").await.expect("a key");
    (world, shelf)
}

async fn switch_off(world: &World) {
    let address = format!("/admin/apps/{PLUGIN}/enabled");
    let body = json!({ "enabled": false });
    let (status, said) = world.admin_send("PUT", &address, body).await;
    assert_eq!(status, 302, "{said}");
}

async fn delete(world: &World, path: &str) -> (u16, String) {
    let address = format!("/admin/apps/{PLUGIN}{path}");
    world.admin_send("DELETE", &address, json!({})).await
}

async fn removed(world: &World) -> Value {
    let view = world
        .page("/store?section=installed", "store/Store", "view")
        .await;
    view["removed"].clone()
}

async fn kept_keys(world: &World) -> usize {
    let cloud = world.app.resolve::<Cloud>().await;
    let mut c = cloud.db.acquire().await.expect("a connection");
    secrets::made_by(&mut c, PLUGIN).await.expect("keys").len()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_app_is_listed_with_its_data_until_that_is_deleted() {
    let (world, _shelf) = installed_with_a_key().await;
    assert_eq!(delete(&world, "/data").await.0, 409);
    switch_off(&world).await;
    assert_eq!(delete(&world, "").await.0, 302);
    let listed = removed(&world).await;
    let kept = kept_keys(&world).await;

    let (status, said) = delete(&world, "/data").await;

    assert_eq!(listed[0]["id"], PLUGIN, "{listed}");
    assert!(listed[0]["removedAt"].as_i64() > Some(0), "{listed}");
    assert_eq!(kept, 1);
    assert_eq!(status, 302, "{said}");
    assert_eq!(removed(&world).await, json!([]));
    assert_eq!(kept_keys(&world).await, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_with_the_second_choice_leaves_nothing_behind() {
    let (world, _shelf) = installed_with_a_key().await;
    switch_off(&world).await;

    let (status, said) = delete(&world, "?data=delete").await;

    assert_eq!(status, 302, "{said}");
    assert_eq!(removed(&world).await, json!([]));
    assert_eq!(kept_keys(&world).await, 0);
}
