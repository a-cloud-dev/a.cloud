use crate::component_http::badge_news::{heard, listening};
use crate::component_http::fixtures::Fixture;
use crate::component_http::store::stocked;
use crate::component_http::store_world::release;
use crate::support;

const APP: &str = "chain-tail";

async fn told_of(version: &'static str) -> Vec<usize> {
    let (world, _shelf) = stocked(&[release(APP, version, Fixture::Tail)]).await;
    support::member(&world.app, "person-1", true).await;
    let server = world.database.process().await;
    let router = server.clone().into_router();
    let mut streams = vec![
        listening(&server, &router, "component-admin").await,
        listening(&server, &router, "person-1").await,
    ];

    world.take_offer(APP).await;

    heard(&mut streams, "event: edition\ndata: chain-tail\n").await
}

#[tokio::test(flavor = "multi_thread")]
async fn only_whoever_develops_an_app_is_told_of_its_new_edition() {
    assert_eq!(told_of("1.0.1-dev.1766786400000").await, [1, 0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_is_told_of_a_published_edition() {
    assert_eq!(told_of("1.0.1").await, [0, 0]);
}
