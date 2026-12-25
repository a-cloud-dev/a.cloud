use std::time::Duration;

use serde_json::json;

use crate::component_http::part_client::{FIRST, SCANNER, Site};

const WORKERS: &str = "[[workers]]\nname = \"delivery\"\n";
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
    assert_eq!(site.health().await["status"], "ok");
    site.switch(false).await;
    tokio::time::sleep(PAUSE).await;
    assert!(site.health().await["status"].is_null());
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
