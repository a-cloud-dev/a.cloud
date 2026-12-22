use std::net::SocketAddr;

use acloud_core::Cloud;
use axum::Router;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::sso::keycloak::{
    self, add_provider, cloud, fresh_login, groups_of, path_of, set_email, sso_login,
};
use crate::support;

async fn router(app: &Application) -> Router {
    app.boot().await.expect("boot");
    let cloud = app.resolve::<Cloud>().await;

    app::http::server::router(app, &cloud)
}

async fn send(
    router: &Router,
    request: axum::http::request::Builder,
    body: &str,
) -> (StatusCode, String) {
    let mut request = request
        .body(axum::body::Body::from(body.to_owned()))
        .expect("request");
    let address: SocketAddr = "198.51.100.5:50000".parse().expect("peer");
    request.extensions_mut().insert(ConnectInfo(address));
    let response = router.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();

    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn assert_alice_provisioned(cloud: &Cloud) {
    let alice = cloud.users.find_by_username("alice").await.expect("alice");
    assert_eq!(alice.display_name, "Alice Anderson");
    assert_eq!(alice.email.as_deref(), Some("alice@example.test"));
    assert_eq!(alice.quota_bytes, Some(2 * 1024 * 1024 * 1024));
    assert!(!alice.is_admin);
    let has_password = cloud.identity.links.has_password(alice.id).await;
    assert!(!has_password.expect("password"));
    assert_eq!(groups_of(cloud, "alice").await, vec!["ops", "staff"]);
    let sessions = cloud.identity.sessions.list(alice.id).await;
    assert_eq!(sessions.expect("sessions").len(), 1);
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn a_member_signs_in_through_keycloak_and_is_provisioned_from_the_claims(app: Application) {
    add_provider(&app, json!({})).await;
    let guest = app.get("/login").await;
    guest
        .assert_inertia()
        .component("auth/Login")
        .has("login.sso");

    let done = sso_login(&app, &guest, "alice").await;

    done.assert_redirect_to("/files").assert_authenticated();
    let cloud = cloud(&app).await;
    assert_alice_provisioned(&cloud).await;
}

async fn start_client_flow(router: &Router) -> (String, String) {
    let request = Request::post("/index.php/login/v2").header("user-agent", "Nextcloud-android");
    let (status, started) = send(router, request, "").await;
    assert_eq!(status, StatusCode::OK);
    let flow: Value = serde_json::from_str(&started).expect("json");
    let poll = flow["poll"]["token"].as_str().expect("poll").to_owned();
    let login = path_of(flow["login"].as_str().expect("login"));

    (poll, login)
}

async fn poll_app_password(router: &Router, poll: &str) -> Value {
    let request = Request::post("/index.php/login/v2/poll")
        .header("content-type", "application/x-www-form-urlencoded");
    let (status, body) = send(router, request, &format!("token={poll}")).await;
    assert_eq!(status, StatusCode::OK);

    serde_json::from_str(&body).expect("json")
}

async fn propfind(router: &Router, login: &str, secret: &str) -> StatusCode {
    let request = Request::builder()
        .method("PROPFIND")
        .uri(format!("/remote.php/dav/files/{login}/"))
        .header("authorization", support::basic(login, secret))
        .header("depth", "0");

    send(router, request, "").await.0
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn a_nextcloud_client_connects_through_sso_and_reaches_webdav_with_an_app_password(
    app: Application,
) {
    add_provider(&app, json!({})).await;
    let router = router(&app).await;
    let (poll, login_path) = start_client_flow(&router).await;

    let browser_hit = app.get(&login_path).await;
    browser_hit.assert_redirect_to("/login");
    let landed = sso_login(&app, &browser_hit, "alice").await;
    landed
        .assert_redirect_to(&login_path)
        .assert_authenticated();
    app.post(&login_path)
        .with_cookies_from(&landed)
        .await
        .assert_redirect();

    let credentials = poll_app_password(&router, &poll).await;
    assert_eq!(credentials["loginName"], "alice");
    let secret = credentials["appPassword"].as_str().expect("app password");
    assert_eq!(
        propfind(&router, "alice", secret).await,
        StatusCode::MULTI_STATUS
    );
    for guess in ["", "!", "password"] {
        assert_eq!(
            propfind(&router, "alice", guess).await,
            StatusCode::UNAUTHORIZED,
            "{guess:?}"
        );
    }
}

async fn assert_linked_and_signs_in_directly(
    app: &Application,
    cloud: &Cloud,
    local: &app::support::Account,
) {
    assert_eq!(link_count(cloud, local.user.id).await, 1);
    fresh_login(app, "dave")
        .await
        .assert_redirect_to("/files")
        .assert_authenticated_as(local);
    assert_eq!(cloud.users.count().await.expect("count"), 2);
}

async fn link_count(cloud: &Cloud, user_id: i64) -> usize {
    cloud
        .identity
        .links
        .list(user_id)
        .await
        .expect("links")
        .len()
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn linking_an_existing_account_needs_the_signed_in_owner_to_confirm(app: Application) {
    add_provider(&app, json!({})).await;
    let local = support::member(&app, "dave-local", false).await;
    let cloud = cloud(&app).await;
    set_email(&cloud, local.user.id, "dave@example.test").await;

    let refused = fresh_login(&app, "dave").await;

    refused.assert_redirect_to("/login").assert_guest();
    assert_eq!(link_count(&cloud, local.user.id).await, 0);
    assert_eq!(cloud.users.count().await.expect("count"), 2);
    confirm_after_password_login(&app, &refused).await;
    assert_linked_and_signs_in_directly(&app, &cloud, &local).await;
}

async fn confirm_after_password_login(app: &Application, jar: &TestResponse) {
    let password = app
        .post("/login")
        .with_cookies_from(jar)
        .form([("login", "dave-local"), ("password", support::PASSWORD)])
        .await;
    password
        .assert_redirect_to("/account/sso/confirm")
        .assert_authenticated();
    app.get("/account/sso/confirm")
        .with_cookies_from(&password)
        .await
        .assert_inertia()
        .component("account/ConfirmSso")
        .has("link.provider");
    app.post("/account/sso/confirm")
        .with_cookies_from(&password)
        .await
        .assert_redirect_to("/account/security");
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn an_unverified_email_claim_cannot_take_over_an_account(app: Application) {
    add_provider(&app, json!({ "linkByVerifiedEmail": true })).await;
    let victim = support::member(&app, "carol-local", false).await;
    let cloud = cloud(&app).await;
    set_email(&cloud, victim.user.id, "carol@example.test").await;

    let attack = fresh_login(&app, "carol").await;

    attack.assert_redirect_to("/login").assert_guest();
    app.get("/login")
        .with_cookies_from(&attack)
        .await
        .assert_inertia()
        .component("auth/Login")
        .equals("login.error", "sso_email_unverified");
    assert!(
        cloud
            .identity
            .links
            .list(victim.user.id)
            .await
            .expect("links")
            .is_empty()
    );
    assert_eq!(cloud.users.count().await.expect("count"), 2);
}

#[laravel::test(app = keycloak::app)]
#[ignore = "needs Keycloak: docker compose -f server/tests/keycloak/compose.yml up -d"]
async fn a_verified_email_links_without_asking_when_the_administrator_allows_it(app: Application) {
    add_provider(
        &app,
        json!({ "linkByVerifiedEmail": true, "claimAdmin": null, "adminValues": [] }),
    )
    .await;
    let local = support::member(&app, "bob-local", false).await;
    let cloud = cloud(&app).await;
    set_email(&cloud, local.user.id, "bob@example.test").await;

    let done = fresh_login(&app, "bob").await;

    done.assert_redirect_to("/files")
        .assert_authenticated_as(&local);
    assert_eq!(
        cloud
            .identity
            .links
            .list(local.user.id)
            .await
            .expect("links")
            .len(),
        1
    );
}
