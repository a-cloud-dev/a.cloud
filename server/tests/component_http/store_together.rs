use crate::component_http::fixtures::Fixture;
use crate::component_http::store::stocked;
use crate::component_http::store_world::{confirming, release};

const TAIL: &str = "chain-tail";
const OTHER: &str = "chain-other";

#[tokio::test]
async fn apps_confirmed_together_are_all_installed() {
    let (world, _shelf) = stocked(&[
        release(TAIL, "1.0.0", Fixture::Tail),
        release(OTHER, "1.0.0", Fixture::Tail),
    ])
    .await;
    let revision = world.revision().await;
    let first = confirming(&world.offer(TAIL).await);
    let second = confirming(&world.offer(OTHER).await);

    let (a, b) = tokio::join!(world.take(TAIL, first), world.take(OTHER, second));

    assert_eq!((a.0, b.0), (302, 302), "{a:?} {b:?}");
    assert_eq!(world.revision().await, revision + 2);
}
