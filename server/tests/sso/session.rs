use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::testing::rights::{knows_node, lagging_node};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::sso::keycloak::{
    self, Browser, add_provider, authorize_url, cloud, fresh_login, groups_of, path_of,
};

fn with_forged_state(callback: &str) -> String {
    let mut forged = url::Url::parse(callback).expect("callback");
    let pairs: Vec<(String, String)> = forged
        .query_pairs()
        .map(|(key, value)| {
            let kept = if key == "state" {
                "forged-state".to_owned()
            } else {
                value.into_owned()
            };
            (key.into_owned(), kept)
        })
        .collect();
    forged.query_pairs_mut().clear().extend_pairs(pairs);

    path_of(forged.as_str())
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn forged_states_and_foreign_sessions_do_not_complete_a_sign_in(app: Application) {
    add_provider(&app, json!({})).await;
    let guest = app.get("/login").await;
    let (start, authorize) = authorize_url(&app, &guest).await;
    let callback = Browser::new()
        .signs_in(&authorize, "alice")
        .await
        .redirect();

    let tampered = app
        .get(with_forged_state(&callback))
        .with_cookies_from(&start)
        .await;
    tampered.assert_redirect_to("/login").assert_guest();
    let after_failure = app
        .get(path_of(&callback))
        .with_cookies_from(&tampered)
        .await;
    after_failure.assert_redirect_to("/login").assert_guest();
    let elsewhere = app.get(path_of(&callback)).await;
    elsewhere.assert_redirect_to("/login").assert_guest();
    assert_eq!(cloud(&app).await.users.count().await.expect("count"), 1);
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn a_callback_works_once_and_the_session_id_changes_at_sign_in(app: Application) {
    add_provider(&app, json!({})).await;
    let guest = app.get("/login").await;
    let (start, authorize) = authorize_url(&app, &guest).await;
    let callback = Browser::new()
        .signs_in(&authorize, "alice")
        .await
        .redirect();

    let done = app.get(path_of(&callback)).with_cookies_from(&start).await;
    done.assert_redirect_to("/files").assert_authenticated();

    app.get(path_of(&callback))
        .with_cookies_from(&start)
        .await
        .assert_redirect_to("/login")
        .assert_guest();
    app.get("/files")
        .with_cookies_from(&start)
        .await
        .assert_redirect_to("/login");
    app.get("/files")
        .with_cookies_from(&guest)
        .await
        .assert_redirect_to("/login");
    app.get("/files").with_cookies_from(&done).await.assert_ok();
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn groups_are_added_and_removed_as_the_provider_changes_them(app: Application) {
    add_provider(&app, json!({})).await;
    let cloud = cloud(&app).await;
    fresh_login(&app, "alice").await.assert_authenticated();
    assert_eq!(groups_of(&cloud, "alice").await, vec!["ops", "staff"]);

    let user = keycloak::kc_user_id("alice").await;
    let ops = keycloak::kc_group_id("ops").await;
    let path = format!("/users/{user}/groups/{ops}");
    assert_eq!(
        keycloak::admin_send(reqwest::Method::DELETE, &path).await,
        204
    );
    fresh_login(&app, "alice").await.assert_authenticated();
    assert_eq!(groups_of(&cloud, "alice").await, vec!["staff"]);

    assert_eq!(keycloak::admin_send(reqwest::Method::PUT, &path).await, 204);
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn the_admin_claim_grants_and_removes_the_administrator_role(app: Application) {
    add_provider(&app, json!({})).await;
    let cloud = cloud(&app).await;
    fresh_login(&app, "dave").await.assert_authenticated();
    assert!(
        cloud
            .users
            .find_by_username("dave")
            .await
            .expect("dave")
            .is_admin
    );

    let user = keycloak::kc_user_id("dave").await;
    let admins = keycloak::kc_group_id("admins").await;
    let path = format!("/users/{user}/groups/{admins}");
    keycloak::admin_send(reqwest::Method::DELETE, &path).await;
    let session = fresh_login(&app, "dave").await;
    session.assert_authenticated();
    assert!(
        !cloud
            .users
            .find_by_username("dave")
            .await
            .expect("dave")
            .is_admin
    );
    app.get("/admin/sso")
        .with_cookies_from(&session)
        .await
        .assert_forbidden();

    keycloak::admin_send(reqwest::Method::PUT, &path).await;
}

fn provider_logout_target(out: &TestResponse) -> String {
    let leave = out
        .header("x-inertia-location")
        .or_else(|| out.header("location"))
        .expect("a redirect to the provider")
        .to_owned();
    let expected = format!("{}/protocol/openid-connect/logout", keycloak::ISSUER);
    assert!(leave.starts_with(&expected), "{leave}");
    assert!(leave.contains("id_token_hint="));

    leave
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn signing_out_ends_the_provider_session_too(app: Application) {
    add_provider(&app, json!({})).await;
    let browser = Browser::new();
    let (start, authorize) = authorize_url(&app, &app.get("/login").await).await;
    let callback = browser.signs_in(&authorize, "alice").await.redirect();
    let done = app.get(path_of(&callback)).with_cookies_from(&start).await;
    done.assert_authenticated();

    let leave = provider_logout_target(&app.post("/logout").with_cookies_from(&done).await);
    let (status, back) = browser.get(&leave).await;

    assert!(status == 302 || status == 303, "{status}");
    assert_eq!(back.as_deref(), Some("http://localhost:18765/login"));
    app.get("/files")
        .with_cookies_from(&done)
        .await
        .assert_redirect_to("/login");
    let (_, again) = authorize_url(&app, &app.get("/login").await).await;
    assert_eq!(browser.get(&again).await.0, 200);
}

async fn serve_on_the_network(app: &Application) {
    let cloud = cloud(app).await;
    app.boot().await.expect("boot");
    let router = app::http::server::router(app, &cloud);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", keycloak::PORT))
        .await
        .expect("bind");
    let options = app::http::server::ServeOptions {
        max_connections: 64,
        header_timeout: std::time::Duration::from_secs(10),
        idle_timeout: std::time::Duration::from_secs(75),
        shutdown_grace: std::time::Duration::from_secs(1),
    };
    tokio::spawn(app::http::server::serve(
        listener,
        router,
        options,
        std::future::pending(),
    ));
}

async fn ends_within_ten_seconds(app: &Application, session: &TestResponse) -> bool {
    for _ in 0..40 {
        let probe = app.get("/files").with_cookies_from(session).await;
        if probe
            .header("location")
            .is_some_and(|to| to.ends_with("/login"))
        {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    false
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn a_back_channel_logout_from_the_provider_ends_the_local_session(app: Application) {
    add_provider(&app, json!({})).await;
    serve_on_the_network(&app).await;
    let done = fresh_login(&app, "frank").await;
    done.assert_authenticated();
    app.get("/files").with_cookies_from(&done).await.assert_ok();

    let user = keycloak::kc_user_id("frank").await;
    let status =
        keycloak::admin_send(reqwest::Method::POST, &format!("/users/{user}/logout")).await;

    assert_eq!(status, 204);
    assert!(
        ends_within_ten_seconds(&app, &done).await,
        "the back-channel logout never reached the application"
    );
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn a_callback_that_takes_the_admin_role_settles_the_rights(app: Application) {
    add_provider(&app, json!({})).await;
    fresh_login(&app, "bob").await.assert_authenticated();
    let cloud = cloud(&app).await;
    make_admin(&cloud, "bob").await;
    lagging_node(&cloud.db, "lagging").await.expect("node");

    fresh_login(&app, "bob").await.assert_authenticated();

    assert!(!is_admin(&cloud, "bob").await);
    let forgotten = async {
        while knows_node(&cloud.db, "lagging").await.expect("node") {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let patience = Duration::from_secs(5);
    tokio::time::timeout(patience, forgotten)
        .await
        .expect("forgotten");
}

async fn account(cloud: &Cloud, username: &str) -> acloud_core::users::User {
    let users = cloud.users.list("", 100, 0).await.expect("users");
    users
        .into_iter()
        .find(|user| user.username == username)
        .expect("the account")
}

async fn make_admin(cloud: &Cloud, username: &str) {
    let user = account(cloud, username).await;
    let update = acloud_core::users::UserUpdate {
        display_name: user.display_name,
        email: user.email,
        is_admin: true,
        is_disabled: user.is_disabled,
        quota_bytes: user.quota_bytes,
    };
    cloud
        .users
        .update(&acloud_core::iam::By::System("test"), user.id, &update)
        .await
        .expect("promote");
}

async fn is_admin(cloud: &Cloud, username: &str) -> bool {
    account(cloud, username).await.is_admin
}
