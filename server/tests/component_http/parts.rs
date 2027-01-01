use std::net::SocketAddr;
use std::time::Duration;

use acloud_base::audit::Recorded;
use acloud_core::Cloud;
use acloud_core::tokens::AppToken;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use laravel::testing::prelude::*;
use serde_json::json;
use tower::ServiceExt;

use crate::component_http::clock::mute;
use crate::component_http::part_client::{
    Client, FIRST, PATIENCE, SCANNER, SECOND, Site, WITHDRAWN,
};
use crate::component_http::recorded::newest;
use crate::support::basic;

async fn password(site: &Site) -> (AppToken, String) {
    let cloud = site.world.app.resolve::<Cloud>().await;
    cloud
        .tokens
        .issue_for(site.world.member.user.id, "phone", Some(SCANNER))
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

    let heard = client.hear().await.expect("the part goes on");
    assert!(heard.contains("write a #[step] function"), "{heard}");
    assert_eq!(client.ask("echo still here").await, "still here");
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

async fn failures(site: &Site, count: usize) -> Vec<Recorded> {
    let written = async {
        loop {
            let mut found = newest(&site.world, 50).await;
            found.retain(|event| {
                matches!(event.action.as_str(), "component.fail" | "component.deny")
            });
            if found.len() >= count {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let found = tokio::time::timeout(PATIENCE, written).await;
    found.expect("the failures are recorded")
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_visitor_tries_is_recorded_once_as_theirs_with_their_address() {
    let site = Site::open("none").await;
    let mut stranger = site.connect(FIRST).await;

    for _ in 0..3 {
        assert!(stranger.ask("mine who").await.starts_with("refused"));
    }
    assert!(stranger.ask("step loop").await.starts_with("refused"));
    let mut found = failures(&site, 2).await;
    let (of_visitor, of_app) = (found.remove(1), found.remove(0));

    assert_eq!(found, []);
    assert_eq!(of_visitor.action, "component.deny");
    let told = (of_visitor.actor_id, of_visitor.actor_name.as_str());
    assert_eq!(told, (None, "a visitor"));
    assert_eq!(of_visitor.ip, FIRST);
    assert_eq!(of_app.actor_name, "");
    assert_eq!(of_app.ip, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_signed_in_person_sets_off_is_recorded_with_their_address() {
    let site = Site::open("always").await;
    let (_, secret) = password(&site).await;
    let mut client = signed_in(&site, FIRST, &secret).await;

    assert!(client.ask("mine loop").await.starts_with("refused"));

    let recorded = failures(&site, 1).await.remove(0);
    let member = &site.world.member.user;
    assert_eq!(recorded.actor_id, Some(member.id));
    assert_eq!(recorded.actor_name, member.username);
    assert_eq!(recorded.ip, FIRST);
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
        .update(&acloud_core::iam::By::System("test"), member.id, &update)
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

    let zones = json!({"zones": [
        {"id": "public", "label": "Public", "rank": 0, "cidrs": [], "proxyHeaderValue": "public"},
        {"id": "admin", "label": "Admin", "rank": 20, "cidrs": ["10.9.0.0/24"],
         "proxyHeaderValue": "admin"},
    ]});
    site.send("PUT", "/admin/network/zones", zones).await;
    let policies = json!({"policies": [{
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

#[tokio::test(flavor = "multi_thread")]
async fn only_a_password_made_for_the_app_opens_its_port_and_it_opens_nothing_else() {
    let site = Site::open("always").await;
    let cloud = site.world.app.resolve::<Cloud>().await;
    let member = &site.world.member.user;
    let (_, whole) = cloud
        .tokens
        .issue(member.id, "laptop")
        .await
        .expect("an app password");
    let (_, own) = password(&site).await;
    let mut client = site.connect(FIRST).await;

    let wrong = client
        .ask(&format!("login {} wrong", member.username))
        .await;
    let refused = client
        .ask(&format!("login {} {whole}", member.username))
        .await;

    assert_eq!(refused, wrong);
    signed_in(&site, FIRST, &own).await;
    let router = app::http::server::router(&site.world.app, &cloud);
    let home = format!("/remote.php/dav/files/{}/", member.username);
    for (path, opened) in [(home.as_str(), 207), ("/ocs/v2.php/cloud/user", 200)] {
        for (secret, status) in [(&whole, opened), (&own, 401)] {
            let method = if opened == 207 { "PROPFIND" } else { "GET" };
            let request = Request::builder()
                .method(method)
                .uri(path)
                .header("depth", "0")
                .header("ocs-apirequest", "true")
                .header("authorization", basic(&member.username, secret))
                .extension(ConnectInfo(SocketAddr::from(([198, 51, 100, 5], 50_000))))
                .body(Body::empty())
                .expect("request");
            let response = router.clone().oneshot(request).await.expect("response");
            assert_eq!(response.status().as_u16(), status, "{path}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_dialog_offers_the_apps_with_a_port_and_no_other() {
    let site = Site::open("none").await;
    let apps = site
        .world
        .page("/account/apps?for=scanner", "account/Apps", "apps")
        .await;
    let chosen = site
        .world
        .page("/account/apps?for=scanner", "account/Apps", "chosen")
        .await;
    assert_eq!(apps, json!([{"id": SCANNER, "name": "App scanner"}]));
    assert_eq!(chosen, SCANNER);

    for (app, status) in [(SCANNER, 201), ("notes", 422)] {
        let response = site
            .world
            .app
            .post("/account/apps")
            .acting_as(&site.world.admin)
            .with_session(json!({
                "identity": { "confirmed": acloud_base::secret::unix_now() }
            }))
            .json(json!({ "name": "phone", "app": app }))
            .await;
        assert_eq!(response.status().as_u16(), status, "{}", response.text());
        if status == 201 {
            assert_eq!(response.json()["token"]["app"]["name"], "App scanner");
        }
    }
    site.switch(false).await;
    let apps = site
        .world
        .page("/account/apps", "account/Apps", "apps")
        .await;
    assert_eq!(apps, json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_that_hears_nothing_closes_the_connections_of_a_deleted_app_password() {
    let site = Site::open("always").await;
    mute(&site.world.app).await;
    let _second = site.second_node().await;
    let (token, secret) = password(&site).await;
    let mut client = signed_in(&site, SECOND, &secret).await;
    let mut stranger = site.connect(SECOND).await;

    let cloud = site.world.app.resolve::<Cloud>().await;
    let owner = site.world.member.user.id;
    cloud.tokens.revoke(owner, token.id).await.expect("revoked");

    assert!(client.is_closed_within(WITHDRAWN).await);
    assert_eq!(stranger.ask("echo on").await, "on");
}
