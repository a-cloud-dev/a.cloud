use laravel::testing::prelude::*;

use crate::component_http::surface::{Edition, bundle_of, code_of, installed, take};
use crate::component_http::world::World;

const IN_DEVELOPMENT: &str = "0.2.0-dev.1766786400000";

async fn sent(world: &World, edition: &Edition, accepts: &str) -> (Option<String>, String) {
    let answer = world
        .app
        .get(bundle_of(edition))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("accept-encoding", accepts)
        .await;
    answer.assert_ok().assert_header("vary", "accept-encoding");
    let coding = answer.header("content-encoding").map(str::to_owned);
    (coding, answer.text())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_of_every_reachable_version_is_sent_as_the_browser_takes_it() {
    let (world, shelf, first) = installed().await;
    let second = take(&world, &shelf, "0.2.0").await;

    for (edition, version) in [(&first, "0.1.0"), (&second, "0.2.0")] {
        let plain = code_of(version).into_bytes();
        let brotli = acloud_apps::brotli_of(&plain).expect("compressed");
        let gzip = acloud_apps::gzip_of(&plain).expect("compressed");
        for (accepts, coding, body) in [
            ("gzip, deflate, br", Some("br"), brotli),
            ("gzip", Some("gzip"), gzip),
            ("identity", None, plain),
        ] {
            let coding = coding.map(str::to_owned);
            let body = String::from_utf8_lossy(&body).into_owned();
            assert_eq!(sent(&world, edition, accepts).await, (coding, body));
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edition_in_development_is_sent_plain_and_the_published_one_before_it_is_not() {
    let (world, shelf, published) = installed().await;
    let in_development = take(&world, &shelf, IN_DEVELOPMENT).await;

    let (coding, body) = sent(&world, &in_development, "gzip, br").await;
    assert_eq!(coding, None);
    assert_eq!(body, code_of(IN_DEVELOPMENT));
    let (coding, _) = sent(&world, &published, "gzip, br").await;
    assert_eq!(coding.as_deref(), Some("br"));
}
