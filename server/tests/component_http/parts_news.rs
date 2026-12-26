use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::testing::rights::cut_channel;

use crate::component_http::part_client::{Client, FIRST, SECOND, Site};

const SILENCE: Duration = Duration::from_millis(500);
const BACK: Duration = Duration::from_secs(10);

async fn listening(site: &Site, host: &str, name: &str) -> Client {
    let mut client = site.connect(host).await;
    let answer = client.ask(&format!("listen {name}")).await;
    assert_eq!(answer, "listening");
    client
}

async fn hears(client: &mut Client, wanted: &str) {
    let heard = tokio::time::timeout(BACK, async {
        while client.hear().await.expect("an open connection") != wanted {}
    });
    assert!(heard.await.is_ok(), "{wanted}");
}

async fn is_silent(client: &mut Client) -> bool {
    tokio::time::timeout(SILENCE, client.hear()).await.is_err()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_step_tells_the_listening_connections_of_every_node() {
    let site = Site::open("none").await;
    let _second = site.second_node().await;
    let mut near = listening(&site, FIRST, "milk").await;
    let mut far = listening(&site, SECOND, "milk").await;
    let mut other = listening(&site, SECOND, "bread").await;
    let mut teller = site.connect(FIRST).await;

    assert_eq!(
        teller.ask("step tell milk is \"low\"").await,
        "step passed on"
    );

    hears(&mut near, "told milk is \"low\"").await;
    hears(&mut far, "told milk is \"low\"").await;
    assert!(is_silent(&mut other).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_step_that_fails_tells_nobody() {
    let site = Site::open("none").await;
    let mut client = listening(&site, FIRST, "milk").await;
    let mut teller = site.connect(FIRST).await;

    let refused = teller.ask("step tell-and-fail milk gone").await;
    assert_eq!(refused, "refused told to fail");
    assert_eq!(teller.ask("step tell milk real").await, "step passed on");

    let mut heard = client.hear().await;
    while heard.as_deref() == Some("missed") {
        heard = client.hear().await;
    }
    assert_eq!(heard.as_deref(), Some("told milk real"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_that_lost_its_notices_says_so_and_hears_again() {
    let site = Site::open("none").await;
    let mut client = listening(&site, FIRST, "milk").await;
    let cloud = site.world.app.resolve::<Cloud>().await;
    let cut = cut_channel(&cloud.db, "acloud_plugin_news").await;
    assert!(cut.expect("cut") >= 1);

    hears(&mut client, "missed").await;

    let mut teller = site.connect(FIRST).await;
    assert_eq!(teller.ask("step tell milk back").await, "step passed on");
    hears(&mut client, "told milk back").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn news_that_are_too_long_are_refused_in_plain_words() {
    let site = Site::open("none").await;
    let mut teller = site.connect(FIRST).await;

    let long = teller
        .ask(&format!("step tell milk {}", "x".repeat(4097)))
        .await;
    assert!(long.contains("at most 4 KiB"), "{long}");
    let whole = teller
        .ask(&format!("step tell milk {}", "x".repeat(4096)))
        .await;
    assert_eq!(whole, "step passed on");
}
