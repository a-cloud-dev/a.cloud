use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::badge_news::{heard, listening};
use crate::component_http::badges::gallery;
use crate::component_http::store_world::Shelf;
use crate::component_http::world::World;
use crate::support;

const THIS_COMPUTER: &str = "127.0.0.1";
const ELSEWHERE: &str = "0.0.0.0";
const IN_DEVELOPMENT: &str = "1.0.1-dev.1766786400000";

struct Updated {
    world: World,
    first: Account,
    told: Vec<usize>,
}

async fn updated_by_another(host: &str, version: &'static str) -> Updated {
    let mut world = World::new().await;
    let mut shelf = Shelf::open().await;
    shelf.url = shelf.url.replace(THIS_COMPUTER, host);
    shelf.publish(&[gallery("1.0.0", "Gallery")]);
    world.subscribe(&shelf).await;
    world.take_offer("gallery").await;
    let second = support::member(&world.app, "person-1", true).await;
    let first = std::mem::replace(&mut world.admin, second);
    shelf.publish(&[gallery(version, "Gallery")]);
    world.sync().await;
    let server = world.database.process().await;
    let router = server.clone().into_router();
    let mut streams = vec![
        listening(&server, &router, "component-admin").await,
        listening(&server, &router, "person-1").await,
    ];

    world.take_offer("gallery").await;

    let told = heard(&mut streams, "event: edition\ndata: gallery\n").await;
    Updated { world, first, told }
}

async fn marked_for(world: &World, person: &Account) -> Value {
    let response = world
        .app
        .get("/apps/gallery")
        .acting_as(person)
        .header("x-acloud-zone", "admin")
        .await;
    response.assert_ok();
    let page = response.assert_inertia();
    page.prop("plugin").expect("the app")["development"].clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn only_whoever_installed_an_edition_in_development_is_told_and_has_it_replaced_at_once() {
    let updated = updated_by_another(THIS_COMPUTER, IN_DEVELOPMENT).await;
    let Updated { world, first, told } = &updated;

    assert_eq!(*told, [0, 1]);
    assert_eq!(marked_for(world, &world.admin).await, json!(IN_DEVELOPMENT));
    for another in [first, &world.member] {
        assert_eq!(marked_for(world, another).await, Value::Null);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_edition_from_a_source_elsewhere_is_never_in_development() {
    let Updated { world, told, .. } = updated_by_another(ELSEWHERE, IN_DEVELOPMENT).await;

    assert_eq!(told, [0, 0]);
    assert_eq!(marked_for(&world, &world.admin).await, Value::Null);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn nobody_is_told_of_a_published_edition() {
    let Updated { world, told, .. } = updated_by_another(THIS_COMPUTER, "1.0.1").await;

    assert_eq!(told, [0, 0]);
    assert_eq!(marked_for(&world, &world.admin).await, Value::Null);
}
