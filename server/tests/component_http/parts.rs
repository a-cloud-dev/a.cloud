use acloud_core::Cloud;
use acloud_core::tokens::AppToken;

use crate::component_http::part_client::{Client, FIRST, SCANNER, SECOND, Site, WITHDRAWN};

async fn password(site: &Site) -> (AppToken, String) {
    let cloud = site.world.app.resolve::<Cloud>().await;
    cloud
        .tokens
        .issue(site.world.member.user.id, "phone")
        .await
        .expect("an app password")
}

async fn signed_in(site: &Site, host: &str, secret: &str) -> Client {
    let mut client = site.connect(host).await;
    let member = &site.world.member.user;
    let answer = client
        .ask(&format!("login {} {secret}", member.username))
        .await;
    assert_eq!(answer, format!("you are {}", member.id));
    client
}

#[tokio::test(flavor = "multi_thread")]
async fn a_step_stores_in_the_database_of_the_app() {
    let site = Site::open("none").await;
    let mut client = site.connect(FIRST).await;

    assert_eq!(client.ask("step add first").await, "step kept");
    assert_eq!(client.ask("step add second").await, "step kept");

    assert_eq!(client.ask("step list").await, "step first,second");
    assert_eq!(client.ask("step fail").await, "refused told to fail");
    assert_eq!(client.ask("echo still here").await, "still here");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_itself_reaches_no_database() {
    let site = Site::open("none").await;
    let mut client = site.connect(FIRST).await;
    assert_eq!(client.ask("step add secret").await, "step kept");

    client.say("reach").await;

    let heard = client.hear().await;
    assert!(
        heard.as_deref().is_none_or(|text| text.starts_with("Err(")),
        "{heard:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_signs_in_with_an_app_password_and_steps_run_in_their_name() {
    let site = Site::open("always").await;
    let (_, secret) = password(&site).await;
    let name = &site.world.member.user.username;
    let mut stranger = site.connect(FIRST).await;

    let wrong = stranger.ask(&format!("login {name} wrong")).await;
    assert_eq!(wrong, "you are nobody");
    assert!(stranger.ask("mine who").await.starts_with("refused"));

    let mut client = signed_in(&site, FIRST, &secret).await;
    let mine = client.ask("mine who").await;
    assert!(mine.starts_with("step ActorKind::User"), "{mine}");
    let own = client.ask("step who").await;
    assert!(own.starts_with("step ActorKind::Service"), "{own}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_app_password_closes_its_connections_on_every_node() {
    let site = Site::open("always").await;
    let _second = site.second_node().await;
    let (token, secret) = password(&site).await;
    let (_, kept) = password(&site).await;
    let mut one = signed_in(&site, FIRST, &secret).await;
    let mut other = signed_in(&site, SECOND, &secret).await;
    let mut staying = signed_in(&site, SECOND, &kept).await;

    let cloud = site.world.app.resolve::<Cloud>().await;
    let owner = site.world.member.user.id;
    cloud.tokens.revoke(owner, token.id).await.expect("revoked");

    let (one, other) = tokio::join!(
        one.is_closed_within(WITHDRAWN),
        other.is_closed_within(WITHDRAWN)
    );
    assert!(one && other, "{one} {other}");
    assert_eq!(staying.ask("echo on").await, "on");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disabled_account_loses_its_connections_on_every_node() {
    let site = Site::open("always").await;
    let _second = site.second_node().await;
    let (_, secret) = password(&site).await;
    let mut one = signed_in(&site, FIRST, &secret).await;
    let mut other = signed_in(&site, SECOND, &secret).await;
    let mut stranger = site.connect(SECOND).await;

    let cloud = site.world.app.resolve::<Cloud>().await;
    let member = &site.world.member.user;
    let update = acloud_core::users::UserUpdate {
        display_name: member.display_name.clone(),
        email: None,
        is_admin: false,
        is_disabled: true,
        quota_bytes: None,
    };
    cloud
        .users
        .update(member.id, &update)
        .await
        .expect("disabled");

    let (one, other) = tokio::join!(
        one.is_closed_within(WITHDRAWN),
        other.is_closed_within(WITHDRAWN)
    );
    assert!(one && other, "{one} {other}");
    assert_eq!(stranger.ask("echo on").await, "on");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_zone_closes_connections_and_lets_nobody_in() {
    let site = Site::open("none").await;
    let _second = site.second_node().await;
    let mut one = site.connect(FIRST).await;
    let mut other = site.connect(SECOND).await;

    let zones = serde_json::json!({"zones": [
        {"id": "public", "label": "Public", "rank": 0, "cidrs": [], "proxyHeaderValue": "public"},
        {"id": "admin", "label": "Admin", "rank": 20, "cidrs": ["10.9.0.0/24"],
         "proxyHeaderValue": "admin"},
    ]});
    site.send("PUT", "/admin/network/zones", zones).await;
    let policies = serde_json::json!({"policies": [{
        "targetKind": "plugin", "targetId": SCANNER, "minZoneId": "admin", "outsideUi": "lock",
        "maskMetadata": false, "allowCrossZoneWriteOnly": false,
    }]});
    site.send("PUT", "/admin/network/policies", policies).await;

    let (one, other) = tokio::join!(
        one.is_closed_within(WITHDRAWN),
        other.is_closed_within(WITHDRAWN)
    );
    assert!(one && other, "{one} {other}");
    assert!(Client::plain(FIRST, site.port).await.is_none());
    assert!(Client::plain(SECOND, site.port).await.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn no_step_runs_for_a_person_whose_app_password_was_just_deleted() {
    let site = Site::open("always").await;
    let (token, secret) = password(&site).await;
    let mut client = signed_in(&site, FIRST, &secret).await;
    assert!(client.ask("mine who").await.starts_with("step "));

    let cloud = site.world.app.resolve::<Cloud>().await;
    let owner = site.world.member.user.id;
    cloud.tokens.revoke(owner, token.id).await.expect("revoked");
    client.say("mine who").await;

    let heard = client.hear().await;
    assert!(
        heard
            .as_deref()
            .is_none_or(|text| text.starts_with("refused")),
        "{heard:?}"
    );
}
