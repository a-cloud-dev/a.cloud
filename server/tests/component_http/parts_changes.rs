use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::testing::rights::{cut_channel, rewrite_stored_port};
use serde_json::json;

use crate::component_http::fixtures::Fixture;
use crate::component_http::part_client::{Client, FIRST, SCANNER, SECOND, Site, WITHDRAWN};

async fn both(site: &Site) -> [Client; 2] {
    [site.connect(FIRST).await, site.connect(SECOND).await]
}

async fn are_gone(site: &Site, clients: &mut [Client; 2]) {
    let [one, other] = clients;
    let (one, other) = tokio::join!(
        one.is_closed_within(WITHDRAWN),
        other.is_closed_within(WITHDRAWN)
    );
    assert!(one && other, "{one} {other}");
    assert!(site.shuts_within(FIRST, WITHDRAWN).await);
    assert!(site.shuts_within(SECOND, WITHDRAWN).await);
}

const TRIAL: std::time::Duration = std::time::Duration::from_secs(90);

#[tokio::test(flavor = "multi_thread")]
async fn a_withdrawn_port_closes_on_every_node() {
    let site = Site::open("none").await;
    let _second = site.second_node().await;
    let mut clients = both(&site).await;

    let grant = json!({"plugin": SCANNER, "capability": "inbound-plain",
        "resource": site.port.to_string(), "granted": false});
    site.send("PUT", "/admin/plugins/components/grants", grant)
        .await;

    are_gone(&site, &mut clients).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_switched_off_app_closes_its_port_and_opens_it_again() {
    let site = Site::open("none").await;
    let _second = site.second_node().await;
    let mut clients = both(&site).await;

    site.switch(false).await;
    are_gone(&site, &mut clients).await;

    site.switch(true).await;
    for mut client in both(&site).await {
        assert_eq!(client.ask("echo back").await, "back");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_app_closes_its_port_on_every_node() {
    let site = Site::open("none").await;
    let _second = site.second_node().await;
    let mut clients = both(&site).await;

    site.switch(false).await;
    let path = format!("/admin/apps/{SCANNER}");
    site.send("DELETE", &path, json!({})).await;

    are_gone(&site, &mut clients).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_update_keeps_the_port_open() {
    let site = Site::open("none").await;
    let mut client = site.connect(FIRST).await;
    assert_eq!(client.ask("step add before").await, "step kept");
    site.shelf
        .publish(&[site.release("2.0.0", Fixture::Scanner)]);
    site.world.sync().await;

    site.world.take_offer(SCANNER).await;

    for _ in 0..40 {
        assert!(!site.is_shut(FIRST).await);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut later = site.connect(FIRST).await;
    assert_eq!(later.ask("step list").await, "step before");
    assert_eq!(site.health().await["status"], "ok");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_cannot_begin_is_not_installed() {
    let site = Site::open("none").await;
    let mut client = site.connect(FIRST).await;
    assert_eq!(client.ask("echo first").await, "first");
    site.shelf
        .publish(&[site.release("2.0.0", Fixture::BrokenScanner)]);
    site.world.sync().await;

    let offer = site.world.offer(SCANNER).await;
    let wanted = crate::component_http::store_world::confirming(&offer);
    let (status, body) = site.world.take(SCANNER, wanted).await;

    assert_ne!(status, 302, "{body}");
    assert_eq!(client.ask("echo same").await, "same");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_only_breathes_is_refused_and_the_next_update_goes_through() {
    let site = Site::open("none").await;
    let mut client = site.connect(FIRST).await;
    assert_eq!(client.ask("echo first").await, "first");
    site.shelf
        .publish(&[site.release("2.0.0", Fixture::BreathingScanner)]);
    site.world.sync().await;
    let offer = site.world.offer(SCANNER).await;
    let wanted = crate::component_http::store_world::confirming(&offer);

    let refused = tokio::time::timeout(TRIAL, site.world.take(SCANNER, wanted)).await;

    let (status, body) = refused.expect("refused in time");
    assert_ne!(status, 302, "{body}");
    assert_eq!(client.ask("echo same").await, "same");
    site.shelf
        .publish(&[site.release("3.0.0", Fixture::Scanner)]);
    site.world.sync().await;
    let next = tokio::time::timeout(TRIAL, site.world.take_offer(SCANNER)).await;
    next.expect("the next update in time");
}

async fn free_port(site: &Site) -> tokio::net::TcpListener {
    let bound = async {
        loop {
            match tokio::net::TcpListener::bind((FIRST, site.port)).await {
                Ok(listener) => break listener,
                Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        }
    };
    tokio::time::timeout(WITHDRAWN, bound)
        .await
        .expect("the port is given back in time")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_in_use_is_said_on_the_health_page_and_opens_later() {
    let site = Site::open("none").await;
    assert_eq!(site.health_until("ok").await["status"], "ok");
    site.switch(false).await;
    let taken = free_port(&site).await;

    site.switch(true).await;

    let check = site.health_until("error").await;
    let text = check["facts"].to_string();
    assert!(text.contains(SCANNER) && text.contains("in use"), "{text}");
    drop(taken);
    site.switch(false).await;
    site.switch(true).await;
    let mut client = site.connect(FIRST).await;
    assert_eq!(client.ask("echo open").await, "open");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stored_part_with_a_port_that_apps_no_longer_get_stays_shut_and_says_why() {
    let site = Site::open("none").await;
    assert_eq!(site.health_until("ok").await["status"], "ok");
    site.switch(false).await;
    drop(free_port(&site).await);
    let cloud = site.world.app.resolve::<Cloud>().await;
    rewrite_stored_port(&cloud.db, SCANNER, 80)
        .await
        .expect("a part from before");

    site.switch(true).await;

    let check = site.check_until("appPorts", "error").await;
    assert_eq!(check["facts"][0]["value"], "App scanner (80)");
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_certificate_an_encrypted_port_stays_shut_and_says_so() {
    let site = Site::hosted("always", false).await;

    let check = site.health_until("error").await;

    let text = check["facts"].to_string();
    assert!(text.contains("PLUGIN_TLS_CERT"), "{text}");
    assert!(site.is_shut(FIRST).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cut_notice_channel_keeps_no_port_open() {
    let site = Site::open("none").await;
    let _second = site.second_node().await;
    let mut clients = both(&site).await;
    let cloud = site.world.app.resolve::<Cloud>().await;
    let cut = cut_channel(&cloud.db, "acloud_plugin_rights")
        .await
        .expect("cut");
    assert!(cut >= 2, "{cut}");

    site.switch(false).await;

    are_gone(&site, &mut clients).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_that_loses_the_database_closes_everything() {
    let site = Site::open("none").await;
    let second = site.second_node().await;
    let [mut one, mut other] = both(&site).await;

    second.resolve::<Cloud>().await.db.close().await;

    assert!(other.is_closed_within(WITHDRAWN).await);
    assert!(site.is_shut(SECOND).await);
    assert_eq!(one.ask("echo on").await, "on");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopping_server_lets_a_step_finish_and_closes_the_rest() {
    let site = Site::open("none").await;
    let mut client = site.connect(FIRST).await;
    client.say("step add last\nversion").await;
    assert_eq!(client.hear().await.as_deref(), Some("one"));

    app::testing::stop_component_runtime(&site.world.app)
        .await
        .expect("stopped");

    assert_eq!(client.hear().await.as_deref(), Some("step kept"));
    assert!(client.is_closed_within(WITHDRAWN).await);
    assert!(site.is_shut(FIRST).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_certificate_that_is_also_for_the_cloud_is_said_on_the_health_page() {
    let site = Site::open("always").await;
    site.health_until("ok").await;

    let check = site.health_check("appCertificate").await;

    assert_eq!(check["status"], "warning", "{check}");
    assert!(check["facts"].to_string().contains("localhost"), "{check}");
}
