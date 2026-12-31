use std::time::Duration;

use acloud_apps::turn;
use acloud_core::Cloud;
use acloud_core::iam::By;
use serde_json::json;

use crate::component_http::clock::mute;
use crate::component_http::part_client::{FIRST, SCANNER, Site, WITHDRAWN};

const WORKERS: &str = "[[workers]]\nname = \"delivery\"\n";
const LOOK: Duration = Duration::from_millis(50);
const PAUSE: Duration = Duration::from_millis(600);

#[tokio::test(flavor = "multi_thread")]
async fn a_part_with_work_runs_on_when_no_port_is_allowed_any_more() {
    let site = Site::reaching(WORKERS).await;
    let mut client = site.connect(FIRST).await;
    assert_eq!(client.ask("echo here").await, "here");
    let grant = json!({"plugin": SCANNER, "capability": "inbound-plain",
        "resource": site.port.to_string(), "granted": false});

    site.send("PUT", "/admin/plugins/components/grants", grant)
        .await;

    assert!(client.is_closed_within(Duration::from_secs(5)).await);
    tokio::time::sleep(PAUSE).await;
    assert!(site.is_shut(FIRST).await);
    site.health_until("ok").await;
    site.switch(false).await;
    let is_gone = async {
        while !site.health().await["status"].is_null() {
            tokio::time::sleep(LOOK).await;
        }
    };
    let in_time = tokio::time::timeout(WITHDRAWN, is_gone).await;
    assert!(in_time.is_ok(), "the work goes on");
}

#[tokio::test(flavor = "multi_thread")]
async fn work_that_fails_is_shown_on_the_health_page_until_it_goes_on() {
    let site = Site::reaching(WORKERS).await;
    let mut client = site.connect(FIRST).await;

    client.say("trouble delivery unreachable").await;
    let check = site.health_until("warning").await;
    assert!(
        check.to_string().contains("delivery: unreachable"),
        "{check}"
    );
    client.say("trouble delivery").await;

    site.health_until("ok").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_that_hears_nothing_ends_the_work_of_a_switched_off_app_in_time() {
    let site = Site::reaching(WORKERS).await;
    let second = site.second_node().await;
    mute(&site.world.app).await;
    let mut client = site.connect(FIRST).await;

    let elsewhere = second.resolve::<Cloud>().await;
    let mut tx = elsewhere.base.begin();
    turn(&mut tx, SCANNER, false, &By::System("test"))
        .await
        .expect("switched off");
    tx.commit().await.expect("switched off");

    assert!(client.is_closed_within(WITHDRAWN).await);
    assert!(site.health().await["status"].is_null());
}
