use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::aging::message_statuses;
use acloud_core::testing::holds::is_an_install_waiting;
use acloud_core::testing::plugin_store::put_key;
use acloud_mail::{Letter, Order, Owner, put};
use acloud_platform::secrets;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Shelf, release};
use crate::component_http::world::{World, package};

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

async fn due_message(world: &World) -> i64 {
    let cloud = world.app.resolve::<Cloud>().await;
    let letter = Letter {
        subject: "Lunch".to_owned(),
        recipients: vec!["bob@example.net".to_owned()],
        content: b"Subject: Lunch".to_vec(),
    };
    let order = Order {
        key: "due",
        send_at: None,
        undo_seconds: 0,
    };
    let owner = Owner {
        user: world.member.user.id,
        app: PLUGIN,
    };
    let c = &mut *cloud.connection().await.expect("a connection");
    put(c, owner, letter, order).await.expect("queued")
}

async fn state(world: &World, message: i64) -> String {
    let cloud = world.app.resolve::<Cloud>().await;
    let found = message_statuses(&cloud.db, message).await;
    found.expect("the message").0
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_app_wanted_to_send_before_it_was_removed_is_not_sent_when_it_returns() {
    let (world, _shelf) = installed_with_a_key().await;
    let message = due_message(&world).await;
    switch_off(&world).await;
    assert_eq!(delete(&world, "").await.0, 302);
    assert_eq!(state(&world, message).await, "waiting");

    world.take_offer(PLUGIN).await;

    assert_eq!(state(&world, message).await, "failed");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_removed_by_another_server_during_its_update_returns_without_its_overdue_mail() {
    let world = World::new().await;
    let old = package(PLUGIN, "1.0.0", Fixture::Tail, "", &[]);
    assert_eq!(world.submit(PLUGIN, "1.0.0", &old).await.0, 200);
    let message = due_message(&world).await;
    let new = package(PLUGIN, "2.0.0", Fixture::Tail, "", &[]);
    let (registry, entry) = world.listed(PLUGIN, "2.0.0", &new).await;
    let cloud = world.app.resolve::<Cloud>().await;
    let mut removing = cloud.base.begin();
    let by = By::System("another server");
    let removed = acloud_apps::uninstall(&mut removing, PLUGIN, &by).await;
    removed.expect("removed");

    let person = world.admin.user.id;
    let update = app::testing::install_component(&world.app, person, &registry, &entry, new);
    let ending = async {
        while !is_an_install_waiting(&cloud.db).await.expect("activity") {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        removing.commit().await
    };
    let (updated, ended) = tokio::join!(update, ending);

    ended.expect("the removal");
    updated.expect("the update");
    assert_eq!(state(&world, message).await, "failed");
}
