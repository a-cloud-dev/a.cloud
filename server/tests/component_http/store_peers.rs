use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

const OPTIONAL: &str = "[peers]\noptional = [\"diary\"]\n";
const ABSENT: &str = "no diary: Failure::Unavailable";
const PRESENT: &str = "diary says 5";

fn asker(version: &'static str) -> Release {
    Release {
        scopes: "",
        sections: OPTIONAL,
        ..release("asker", version, Fixture::Asker)
    }
}

fn diary(version: &'static str, fixture: Fixture) -> Release {
    Release {
        scopes: "",
        ..release("diary", version, fixture)
    }
}

async fn ask(world: &World) -> (u16, String) {
    let response = world
        .app
        .get("/plugins/asker/api/today")
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    (response.status().as_u16(), response.text())
}

async fn assert_answers(world: &World, expected: &str) {
    assert_eq!(ask(world).await, (200, expected.to_owned()));
}

async fn publish(world: &World, shelf: &Shelf, releases: &[Release]) {
    shelf.publish(releases);
    world.sync().await;
}

async fn works_without(world: &World) -> Value {
    let path = "/admin/apps/asker";
    world.page(path, "admin/App", "app").await["worksWithout"].clone()
}

async fn switch_diary(world: &World, enabled: bool) {
    let body = json!({ "enabled": enabled });
    let (status, body) = world
        .admin_send("PUT", "/admin/apps/diary/enabled", body)
        .await;
    assert_eq!(status, 302, "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_app_that_is_not_there_answers_unavailable_and_binds_when_it_arrives() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[asker("1.0.0"), diary("1.0.0", Fixture::Diary)]);
    world.subscribe(&shelf).await;

    world.take_offer("asker").await;
    assert_answers(&world, ABSENT).await;

    world.take_offer("diary").await;
    assert_answers(&world, PRESENT).await;
    assert_eq!(works_without(&world).await, json!([]));

    switch_diary(&world, false).await;
    assert_answers(&world, ABSENT).await;
    switch_diary(&world, true).await;
    assert_answers(&world, PRESENT).await;

    switch_diary(&world, false).await;
    let (status, body) = world
        .admin_send("DELETE", "/admin/apps/diary", json!({}))
        .await;
    assert_eq!(status, 302, "{body}");
    assert_answers(&world, ABSENT).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_optional_app_of_another_shape_blocks_neither_side_and_binds_once_they_fit() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[asker("1.0.0"), diary("2.0.0", Fixture::ReshapedDiary)]);
    world.subscribe(&shelf).await;

    world.take_offer("diary").await;
    world.take_offer("asker").await;
    assert_answers(&world, ABSENT).await;
    assert_eq!(works_without(&world).await, json!(["App diary"]));

    publish(
        &world,
        &shelf,
        &[asker("1.0.0"), diary("3.0.0", Fixture::Diary)],
    )
    .await;
    world.take_offer("diary").await;
    assert_answers(&world, PRESENT).await;
    assert_eq!(works_without(&world).await, json!([]));

    let next = diary("4.0.0", Fixture::ReshapedDiary);
    publish(&world, &shelf, &[asker("1.0.0"), next]).await;
    world.take_offer("diary").await;
    assert_answers(&world, ABSENT).await;

    let both = [asker("1.1.0"), diary("4.0.0", Fixture::ReshapedDiary)];
    publish(&world, &shelf, &both).await;
    world.take_offer("asker").await;
    assert_answers(&world, ABSENT).await;
}
